use crate::sales::{ensure_can_view, sale_detail};
use crate::settings::get_setting;
use crate::{money, Pos, PrintJob, Result};
use rusqlite::params;
use std::panic::{catch_unwind, AssertUnwindSafe};

const WIDTH: usize = 40;

fn center(s: &str) -> String {
    let n = s.chars().count();
    if n >= WIDTH {
        return s.to_string();
    }
    format!("{}{}", " ".repeat((WIDTH - n) / 2), s)
}

fn two_cols(left: &str, right: &str) -> String {
    let (l, r) = (left.chars().count(), right.chars().count());
    if l + r + 1 >= WIDTH {
        return format!("{left} {right}");
    }
    format!("{left}{}{right}", " ".repeat(WIDTH - l - r))
}

fn qty(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{n:.0}")
    } else {
        format!("{n:.2}")
    }
}

impl Pos {
    /// Ticket en texto plano de 40 columnas (útil para impresoras térmicas).
    pub fn render_ticket(&self, sale_id: i64) -> Result<String> {
        let user = self.user()?;
        let conn = self.conn()?;
        ensure_can_view(&conn, &user, sale_id)?;
        let d = sale_detail(&conn, sale_id)?;
        let name = get_setting(&conn, "business_name")?.unwrap_or_default();
        let address = get_setting(&conn, "business_address")?.unwrap_or_default();
        let phone = get_setting(&conn, "business_phone")?.unwrap_or_default();
        let footer = get_setting(&conn, "ticket_footer")?.unwrap_or_default();
        let sep = "-".repeat(WIDTH);

        let mut out: Vec<String> = vec![center(&name)];
        if !address.is_empty() {
            out.push(center(&address));
        }
        if !phone.is_empty() {
            out.push(center(&format!("Tel. {phone}")));
        }
        out.push(sep.clone());
        out.push(format!("Folio: {}", d.sale.folio));
        out.push(format!("Fecha: {}", d.sale.created_at));
        if let Some(c) = &d.sale.cashier {
            out.push(format!("Atendió: {c}"));
        }
        if let Some(c) = &d.sale.customer_name {
            out.push(format!("Cliente: {c}"));
        }
        if d.sale.status == "cancelled" {
            out.push(center("*** CANCELADA ***"));
        }
        out.push(sep.clone());
        for it in &d.items {
            out.push(it.name.clone());
            out.push(two_cols(&format!("  {} x {}", qty(it.quantity), money::fmt(it.unit_price)), &money::fmt(it.total)));
        }
        out.push(sep.clone());
        out.push(two_cols("Subtotal", &money::fmt(d.sale.subtotal)));
        if d.sale.discount > 0 {
            out.push(two_cols("Descuento", &format!("-{}", money::fmt(d.sale.discount))));
        }
        out.push(two_cols("Impuestos", &money::fmt(d.sale.tax)));
        out.push(two_cols("TOTAL", &money::fmt(d.sale.total)));
        out.push(two_cols(&format!("Pago ({})", d.sale.payment_method), &money::fmt(d.sale.amount_paid)));
        if d.sale.change_amount > 0 {
            out.push(two_cols("Cambio", &money::fmt(d.sale.change_amount)));
        }
        out.push(sep);
        if !footer.is_empty() {
            out.push(center(&footer));
        }
        Ok(out.join("\n"))
    }

    /// Envía el ticket a `printer` y registra el resultado.
    ///
    /// Garantía: un error (o incluso un pánico) de la impresora se anota en `print_jobs`
    /// pero NUNCA modifica la venta, el inventario ni la caja.
    pub fn print_sale<F>(&self, sale_id: i64, printer: F) -> Result<PrintJob>
    where
        F: FnOnce(&str) -> std::result::Result<(), String>,
    {
        let text = self.render_ticket(sale_id)?;
        let outcome = catch_unwind(AssertUnwindSafe(|| printer(&text)))
            .unwrap_or_else(|_| Err("La impresora falló de forma inesperada".to_string()));
        self.record_print(sale_id, outcome)
    }

    /// Registra el resultado de un intento de impresión hecho fuera del núcleo (p. ej. el diálogo
    /// de impresión del sistema). Solo escribe en `print_jobs`.
    pub fn record_print(&self, sale_id: i64, outcome: std::result::Result<(), String>) -> Result<PrintJob> {
        let user = self.user()?;
        let conn = self.conn()?;
        ensure_can_view(&conn, &user, sale_id)?;
        let (status, error) = match &outcome {
            Ok(()) => ("ok", None),
            Err(e) => ("error", Some(e.clone())),
        };
        conn.execute(
            "INSERT INTO print_jobs (sale_id, user_id, status, error) VALUES (?1,?2,?3,?4)",
            params![sale_id, user.id, status, error],
        )?;
        let id = conn.last_insert_rowid();
        let created_at: String =
            conn.query_row("SELECT created_at FROM print_jobs WHERE id = ?1", params![id], |r| r.get(0))?;
        Ok(PrintJob { id, sale_id, status: status.into(), error, created_at })
    }

    pub fn list_print_jobs(&self, sale_id: i64) -> Result<Vec<PrintJob>> {
        let user = self.user()?;
        let conn = self.conn()?;
        ensure_can_view(&conn, &user, sale_id)?;
        let mut stmt = conn.prepare(
            "SELECT id, sale_id, status, error, created_at FROM print_jobs WHERE sale_id = ?1 ORDER BY id",
        )?;
        let rows = stmt
            .query_map(params![sale_id], |r| {
                Ok(PrintJob {
                    id: r.get(0)?,
                    sale_id: r.get(1)?,
                    status: r.get(2)?,
                    error: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
}
