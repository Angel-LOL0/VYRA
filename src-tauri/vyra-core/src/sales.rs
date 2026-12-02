use crate::audit::audit;
use crate::error::forbidden;
use crate::settings::get_setting;
use crate::{
    money, nz, Error, PaymentRow, Pos, Result, Role, Sale, SaleDetail, SaleInput, SaleItem, User,
};
use rusqlite::types::Value;
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use std::collections::HashMap;

/// Punto de fallo inyectable. SOLO para pruebas: permite simular que el proceso se interrumpe
/// a mitad de una venta y comprobar que no queda nada a medias.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    None,
    /// Error justo después de insertar las partidas (antes de descontar inventario).
    AfterItems,
    /// Error después de descontar inventario (antes de registrar el pago).
    AfterStock,
    /// Pánico después de registrar el pago (antes del COMMIT).
    PanicBeforeCommit,
    /// Muerte súbita del proceso (sin desenrollar la pila) antes del COMMIT: como un corte de luz.
    AbortBeforeCommit,
}

pub(crate) const SALE_SELECT: &str = "SELECT s.id, s.folio, s.customer_id, c.name, s.user_id, u.display_name, \
     s.subtotal, s.discount, s.tax, s.total, s.payment_method, s.amount_paid, s.change_amount, \
     s.status, s.created_at, s.note \
     FROM sales s LEFT JOIN customers c ON c.id = s.customer_id LEFT JOIN users u ON u.id = s.user_id";

fn map_sale(r: &Row) -> rusqlite::Result<Sale> {
    Ok(Sale {
        id: r.get(0)?,
        folio: r.get(1)?,
        customer_id: r.get(2)?,
        customer_name: r.get(3)?,
        user_id: r.get(4)?,
        cashier: r.get(5)?,
        subtotal: r.get(6)?,
        discount: r.get(7)?,
        tax: r.get(8)?,
        total: r.get(9)?,
        payment_method: r.get(10)?,
        amount_paid: r.get(11)?,
        change_amount: r.get(12)?,
        status: r.get(13)?,
        created_at: r.get(14)?,
        note: r.get(15)?,
    })
}

pub(crate) fn sale_detail(conn: &Connection, id: i64) -> Result<SaleDetail> {
    let sale = conn
        .query_row(&format!("{SALE_SELECT} WHERE s.id = ?1"), params![id], map_sale)
        .optional()?
        .ok_or("Venta no encontrada")?;
    let mut stmt = conn.prepare(
        "SELECT product_id, name, quantity, unit_price, discount, tax_rate, total \
         FROM sale_items WHERE sale_id = ?1 ORDER BY id",
    )?;
    let items = stmt
        .query_map(params![id], |r| {
            Ok(SaleItem {
                product_id: r.get(0)?,
                name: r.get(1)?,
                quantity: r.get(2)?,
                unit_price: r.get(3)?,
                discount: r.get(4)?,
                tax_rate: r.get(5)?,
                total: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut stmt = conn.prepare(
        "SELECT method, amount, tendered, change_amount FROM payments WHERE sale_id = ?1 ORDER BY id",
    )?;
    let payments = stmt
        .query_map(params![id], |r| {
            Ok(PaymentRow {
                method: r.get(0)?,
                amount: r.get(1)?,
                tendered: r.get(2)?,
                change_amount: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(SaleDetail { sale, items, payments, replayed: false })
}

/// Los cajeros solo pueden consultar sus propias ventas.
pub(crate) fn ensure_can_view(conn: &Connection, user: &User, sale_id: i64) -> Result<()> {
    let owner: Option<Option<i64>> = conn
        .query_row("SELECT user_id FROM sales WHERE id = ?1", params![sale_id], |r| r.get(0))
        .optional()?;
    match owner {
        None => Err("Venta no encontrada".into()),
        Some(o) if user.role == Role::Admin || o == Some(user.id) => Ok(()),
        Some(_) => forbidden("Solo puedes consultar tus propias ventas"),
    }
}

struct Line {
    product_id: i64,
    name: String,
    quantity: f64,
    unit_price: i64,
    unit_cost: i64,
    discount: i64,
    tax_rate: f64,
    total: i64,
    tracked: bool,
}

impl Pos {
    /// Registra una venta completa: valida, calcula impuestos (precios con impuesto incluido),
    /// descuenta inventario, registra el pago y la liga a la caja abierta.
    ///
    /// * Todo ocurre en UNA transacción: si algo falla (o el proceso muere) no queda nada.
    /// * `client_token` hace la operación idempotente: reenviarlo devuelve la venta original.
    /// * Los cajeros no pueden cambiar precios, dar descuentos por línea ni superar el
    ///   descuento máximo configurado.
    pub fn create_sale(&self, input: SaleInput) -> Result<SaleDetail> {
        self.create_sale_with_fault(input, Fault::None)
    }

    /// Igual que [`create_sale`] pero permitiendo inyectar un fallo (solo pruebas).
    #[doc(hidden)]
    pub fn create_sale_with_fault(&self, input: SaleInput, fault: Fault) -> Result<SaleDetail> {
        let user = self.user()?;
        let token = input.client_token.trim().to_string();
        if token.is_empty() {
            return Err("Falta el identificador de la operación de cobro".into());
        }
        if input.items.is_empty() {
            return Err("El carrito está vacío".into());
        }
        if !["cash", "card", "transfer"].contains(&input.payment_method.as_str()) {
            return Err("Método de pago no válido".into());
        }
        money::check(input.discount, "El descuento")?;
        money::check(input.amount_paid, "El monto recibido")?;

        let mut conn = self.conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

        // 0) Idempotencia: ¿esta operación ya se registró?
        let existing: Option<i64> = tx
            .query_row("SELECT id FROM sales WHERE client_token = ?1", params![token], |r| r.get(0))
            .optional()?;
        if let Some(id) = existing {
            let mut detail = sale_detail(&tx, id)?;
            detail.replayed = true;
            return Ok(detail);
        }

        // 1) Debe haber una caja abierta
        let session_id: i64 = tx
            .query_row("SELECT id FROM cash_sessions WHERE status = 'open' LIMIT 1", [], |r| r.get(0))
            .optional()?
            .ok_or("Abre la caja antes de registrar ventas")?;

        // 2) Resolver líneas contra la base de datos (precios del servidor)
        let mut lines: Vec<Line> = Vec::new();
        for it in &input.items {
            if !it.quantity.is_finite() || it.quantity <= 0.0 || it.quantity > money::MAX_QTY {
                return Err("Cantidad no válida".into());
            }
            money::check(it.unit_price, "El precio")?;
            money::check(it.discount, "El descuento")?;
            let row: Option<(String, i64, f64, i64, bool)> = tx
                .query_row(
                    "SELECT name, price, tax_rate, cost, track_stock FROM products WHERE id = ?1 AND active = 1",
                    params![it.product_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .optional()?;
            let (name, price, tax_rate, cost, tracked) = row.ok_or("Un producto del carrito ya no existe")?;
            let unit_price = if it.unit_price != price {
                if user.role != Role::Admin {
                    return forbidden("Solo un administrador puede cambiar precios");
                }
                it.unit_price
            } else {
                price
            };
            if it.discount > 0 && user.role != Role::Admin {
                return forbidden("Solo un administrador puede dar descuentos por producto");
            }
            let line_gross = money::mul_qty(unit_price, it.quantity)?;
            if it.discount > line_gross {
                return Err(format!("El descuento de «{name}» es mayor al importe de la línea").into());
            }
            lines.push(Line {
                product_id: it.product_id,
                name,
                quantity: it.quantity,
                unit_price,
                unit_cost: cost,
                discount: it.discount,
                tax_rate,
                total: line_gross - it.discount,
                tracked,
            });
        }

        // 3) Existencias (sumando líneas repetidas del mismo producto)
        let mut needed: HashMap<i64, f64> = HashMap::new();
        for l in lines.iter().filter(|l| l.tracked) {
            *needed.entry(l.product_id).or_insert(0.0) += l.quantity;
        }
        for (pid, qty) in &needed {
            let (stock, name): (f64, String) = tx.query_row(
                "SELECT stock, name FROM products WHERE id = ?1",
                params![pid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if stock + 0.000001 < *qty {
                return Err(format!("Existencias insuficientes de «{name}» (disponible: {stock})").into());
            }
        }

        // 4) Totales
        let amounts: Vec<i64> = lines.iter().map(|l| l.total).collect();
        let gross: i64 = amounts
            .iter()
            .try_fold(0i64, |a, v| a.checked_add(*v))
            .filter(|g| *g <= money::MAX_MONEY)
            .ok_or_else(|| format!("El total de la venta supera el máximo permitido ({})", money::fmt(money::MAX_MONEY)))?;
        let discount = input.discount;
        if discount > gross {
            return Err("El descuento no puede ser mayor al total de la venta".into());
        }
        if user.role != Role::Admin && discount > 0 {
            let max_pct: f64 = get_setting(&tx, "cashier_max_discount_pct")?
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0.0);
            // discount / gross ≤ pct / 100  ⇔  discount × 10 000 ≤ gross × puntos_base
            if discount as i128 * 10_000 > gross as i128 * money::rate_bp(max_pct)? as i128 {
                return forbidden(&format!(
                    "Los cajeros pueden aplicar hasta {max_pct}% de descuento; pide autorización a un administrador"
                ));
            }
        }
        let total = gross - discount;
        if gross > money::MAX_MONEY {
            return Err(format!("El total de la venta supera el máximo permitido ({})", money::fmt(money::MAX_MONEY)).into());
        }
        // El descuento se reparte entre partidas sin perder centavos; el impuesto (incluido en el
        // precio) se calcula por partida sobre su importe ya descontado.
        let shares = money::allocate(discount, &amounts);
        let tax: i64 = lines
            .iter()
            .zip(&shares)
            .map(|(l, s)| -> Result<i64> {
                Ok(money::tax_included(l.total - s, money::rate_bp(l.tax_rate)?)?)
            })
            .collect::<Result<Vec<i64>>>()?
            .into_iter()
            .sum();
        let subtotal = total - tax;

        // 5) Pago
        let (tendered, change) = if input.payment_method == "cash" {
            if input.amount_paid < total {
                return Err("El monto recibido es menor al total".into());
            }
            (input.amount_paid, input.amount_paid - total)
        } else {
            (total, 0)
        };

        // 6) Cabecera
        tx.execute(
            "INSERT INTO sales (folio, client_token, customer_id, user_id, subtotal, discount, tax, total, \
             payment_method, amount_paid, change_amount, status, cash_session_id, note) \
             VALUES ('', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'completed', ?11, ?12)",
            params![
                token,
                input.customer_id,
                user.id,
                subtotal,
                discount,
                tax,
                total,
                input.payment_method,
                tendered,
                change,
                session_id,
                nz(input.note)
            ],
        )?;
        let sale_id = tx.last_insert_rowid();
        let folio = format!("V-{sale_id:06}");
        tx.execute("UPDATE sales SET folio = ?1 WHERE id = ?2", params![folio, sale_id])?;

        // 7) Partidas
        for l in &lines {
            tx.execute(
                "INSERT INTO sale_items (sale_id, product_id, name, quantity, unit_price, unit_cost, discount, \
                 tax_rate, total, tracked) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![
                    sale_id, l.product_id, l.name, l.quantity, l.unit_price, l.unit_cost, l.discount, l.tax_rate,
                    l.total, l.tracked
                ],
            )?;
        }
        if fault == Fault::AfterItems {
            return Err(Error::Msg("Fallo simulado después de las partidas".into()));
        }

        // 8) Descontar existencias (con candado: nunca deja stock negativo)
        for l in lines.iter().filter(|l| l.tracked) {
            let changed = tx.execute(
                "UPDATE products SET stock = stock - ?1 WHERE id = ?2 AND stock >= ?1 - 0.000001",
                params![l.quantity, l.product_id],
            )?;
            if changed != 1 {
                return Err(format!("Existencias insuficientes de «{}»", l.name).into());
            }
            tx.execute(
                "INSERT INTO stock_movements (product_id, user_id, sale_id, kind, quantity, note) \
                 VALUES (?1, ?2, ?3, 'sale', ?4, ?5)",
                params![l.product_id, user.id, sale_id, -l.quantity, format!("Venta {folio}")],
            )?;
        }
        if fault == Fault::AfterStock {
            return Err(Error::Msg("Fallo simulado después de descontar inventario".into()));
        }

        // 9) Registrar el pago
        tx.execute(
            "INSERT INTO payments (sale_id, method, amount, tendered, change_amount) VALUES (?1,?2,?3,?4,?5)",
            params![sale_id, input.payment_method, total, tendered, change],
        )?;
        audit(&tx, Some(&user), "sale.create", &format!("{folio} total {} ({})", money::fmt(total), input.payment_method))?;
        if fault == Fault::PanicBeforeCommit {
            panic!("Fallo simulado antes del COMMIT");
        }
        if fault == Fault::AbortBeforeCommit {
            std::process::abort();
        }

        let detail = sale_detail(&tx, sale_id)?;
        tx.commit()?;
        Ok(detail)
    }

    pub fn list_sales(&self, from: Option<String>, to: Option<String>, limit: Option<i64>) -> Result<Vec<Sale>> {
        let user = self.user()?;
        let conn = self.conn()?;
        let mut sql = format!("{SALE_SELECT} WHERE 1=1");
        let mut args: Vec<Value> = Vec::new();
        if user.role != Role::Admin {
            args.push(Value::Integer(user.id));
            sql.push_str(&format!(" AND s.user_id = ?{}", args.len()));
        }
        if let Some(f) = from.filter(|s| !s.is_empty()) {
            args.push(Value::Text(f));
            sql.push_str(&format!(" AND date(s.created_at) >= ?{}", args.len()));
        }
        if let Some(t) = to.filter(|s| !s.is_empty()) {
            args.push(Value::Text(t));
            sql.push_str(&format!(" AND date(s.created_at) <= ?{}", args.len()));
        }
        sql.push_str(&format!(" ORDER BY s.id DESC LIMIT {}", limit.unwrap_or(300).clamp(1, 5000)));
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(args.iter()), map_sale)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_sale(&self, id: i64) -> Result<SaleDetail> {
        let user = self.user()?;
        let conn = self.conn()?;
        ensure_can_view(&conn, &user, id)?;
        sale_detail(&conn, id)
    }

    /// Cancela una venta y devuelve las existencias (solo administradores). Solo se pueden
    /// cancelar ventas de la caja abierta: una caja ya cerrada no se modifica.
    pub fn cancel_sale(&self, id: i64, reason: Option<String>) -> Result<()> {
        let admin = self.admin()?;
        let mut conn = self.conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(String, Option<i64>, String)> = tx
            .query_row(
                "SELECT status, cash_session_id, folio FROM sales WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (status, session_id, folio) = row.ok_or("Venta no encontrada")?;
        if status == "cancelled" {
            return Err("La venta ya estaba cancelada".into());
        }
        if let Some(sid) = session_id {
            let sstatus: String =
                tx.query_row("SELECT status FROM cash_sessions WHERE id = ?1", params![sid], |r| r.get(0))?;
            if sstatus != "open" {
                return Err("La caja de esta venta ya fue cerrada: no se puede cancelar".into());
            }
        }

        let items: Vec<(Option<i64>, f64, bool)> = {
            let mut stmt =
                tx.prepare("SELECT product_id, quantity, tracked FROM sale_items WHERE sale_id = ?1")?;
            let rows = stmt
                .query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        };
        for (product_id, qty, tracked) in items {
            let (Some(pid), true) = (product_id, tracked) else { continue };
            tx.execute("UPDATE products SET stock = stock + ?1 WHERE id = ?2", params![qty, pid])?;
            tx.execute(
                "INSERT INTO stock_movements (product_id, user_id, sale_id, kind, quantity, note) \
                 VALUES (?1, ?2, ?3, 'return', ?4, ?5)",
                params![pid, admin.id, id, qty, format!("Cancelación {folio}")],
            )?;
        }
        tx.execute("UPDATE sales SET status = 'cancelled' WHERE id = ?1", params![id])?;
        audit(
            &tx,
            Some(&admin),
            "sale.cancel",
            &format!("{folio}{}", nz(reason).map(|r| format!(": {r}")).unwrap_or_default()),
        )?;
        tx.commit()?;
        Ok(())
    }
}
