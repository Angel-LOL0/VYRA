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

/// Convierte un texto Unicode a bytes CP437 imprimibles por la mayoría de
/// impresoras térmicas baratas. Los caracteres fuera de CP437 se transliteran
/// a ASCII cercano; si no hay equivalente razonable, se omiten.
pub fn to_cp437(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 16);
    for ch in text.chars() {
        if let Some(b) = cp437_byte(ch) {
            out.push(b);
        } else if let Some(ascii) = transliterate(ch) {
            out.extend_from_slice(ascii.as_bytes());
        }
        // sin equivalente: se omite para no enviar bytes inválidos a la impresora
    }
    out
}

fn cp437_byte(ch: char) -> Option<u8> {
    let code = ch as u32;
    match code {
        0x00..=0x7F => Some(code as u8),
        0x00A0 => Some(0xFF), // NBSP
        0x00A1 => Some(0xAD), // ¡
        0x00A2 => Some(0x9B), // ¢
        0x00A3 => Some(0x9C), // £
        0x00A5 => Some(0x9D), // ¥
        0x00AA => Some(0xA6), // ª
        0x00AB => Some(0xAE), // «
        0x00AC => Some(0xAA), // ¬
        0x00B0 => Some(0xF8), // °
        0x00B1 => Some(0xF1), // ±
        0x00B2 => Some(0xFD), // ²
        0x00B5 => Some(0xE6), // µ
        0x00B7 => Some(0xFA), // ·
        0x00BA => Some(0xA7), // º
        0x00BB => Some(0xAF), // »
        0x00BC => Some(0xAC), // ¼
        0x00BD => Some(0xAB), // ½
        0x00BF => Some(0xA8), // ¿
        0x00C4 => Some(0x8E), // Ä
        0x00C5 => Some(0x8F), // Å
        0x00C6 => Some(0x92), // Æ
        0x00C7 => Some(0x80), // Ç
        0x00C9 => Some(0x90), // É
        0x00D1 => Some(0xA5), // Ñ
        0x00D6 => Some(0x99), // Ö
        0x00DC => Some(0x9A), // Ü
        0x00DF => Some(0xE1), // ß
        0x00E0 => Some(0x85), // à
        0x00E1 => Some(0xA0), // á
        0x00E2 => Some(0x83), // â
        0x00E4 => Some(0x84), // ä
        0x00E5 => Some(0x86), // å
        0x00E6 => Some(0x91), // æ
        0x00E7 => Some(0x87), // ç
        0x00E8 => Some(0x8A), // è
        0x00E9 => Some(0x82), // é
        0x00EA => Some(0x88), // ê
        0x00EB => Some(0x89), // ë
        0x00EC => Some(0x8D), // ì
        0x00ED => Some(0xA1), // í
        0x00EE => Some(0x8C), // î
        0x00EF => Some(0x8B), // ï
        0x00F1 => Some(0xA4), // ñ
        0x00F2 => Some(0x95), // ò
        0x00F3 => Some(0xA2), // ó
        0x00F4 => Some(0x93), // ô
        0x00F6 => Some(0x94), // ö
        0x00F7 => Some(0xF6), // ÷
        0x00F9 => Some(0x97), // ù
        0x00FA => Some(0xA3), // ú
        0x00FB => Some(0x96), // û
        0x00FC => Some(0x81), // ü
        0x00FF => Some(0x98), // ÿ
        0x0192 => Some(0x9F), // ƒ
        0x03B1 => Some(0xE0), // α
        0x03C0 => Some(0xE3), // π
        0x03A3 => Some(0xE4), // Σ
        0x03C3 => Some(0xE5), // σ
        0x03BC => Some(0xE6), // μ
        0x03C4 => Some(0xE7), // τ
        0x03A6 => Some(0xE8), // Φ
        0x0398 => Some(0xE9), // Θ
        0x03A9 => Some(0xEA), // Ω
        0x03B4 => Some(0xEB), // δ
        0x221E => Some(0xEC), // ∞
        0x03C6 => Some(0xED), // φ
        0x03B5 => Some(0xEE), // ε
        0x2229 => Some(0xEF), // ∩
        0x2261 => Some(0xF0), // ≡
        0x2265 => Some(0xF2), // ≥
        0x2264 => Some(0xF3), // ≤
        0x2320 => Some(0xF4), // ⌠
        0x2321 => Some(0xF5), // ⌡
        0x2248 => Some(0xF7), // ≈
        0x2219 => Some(0xF9), // ∙
        0x221A => Some(0xFB), // √
        0x207F => Some(0xFC), // ⁿ
        0x25A0 => Some(0xFE), // ■
        _ => None,
    }
}

fn transliterate(ch: char) -> Option<&'static str> {
    match ch {
        'Á' | 'À' | 'Â' | 'Ã' => Some("A"),
        'á' | 'à' | 'â' | 'ã' => Some("a"),
        'É' | 'È' | 'Ê' | 'Ë' => Some("E"),
        'é' | 'è' | 'ê' | 'ë' => Some("e"),
        'Í' | 'Ì' | 'Î' | 'Ï' => Some("I"),
        'í' | 'ì' | 'î' | 'ï' => Some("i"),
        'Ó' | 'Ò' | 'Ô' | 'Õ' => Some("O"),
        'ó' | 'ò' | 'ô' | 'õ' => Some("o"),
        'Ú' | 'Ù' | 'Û' => Some("U"),
        'ú' | 'ù' | 'û' => Some("u"),
        'Ñ' => Some("N"),
        'ñ' => Some("n"),
        'Ç' => Some("C"),
        'ç' => Some("c"),
        '€' => Some("EUR"),
        'β' | 'Β' => Some("B"),
        '—' | '–' => Some("-"),
        '‘' | '’' | '´' | '`' => Some("'"),
        '“' | '”' => Some("\""),
        '…' => Some("..."),
        '\u{00A0}' => Some(" "),
        _ => None,
    }
}

/// Comandos ESC/POS mínimos para una impresora térmica de 80mm.
fn escpos_wrap(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 32);
    out.extend_from_slice(&[0x1B, 0x40]); // ESC @ - inicializar
    out.extend_from_slice(&[0x1B, 0x74, 0x00]); // ESC t 0 - página de códigos CP437 (USA)
    out.extend_from_slice(&to_cp437(text));
    if !text.ends_with('\n') {
        out.push(b'\n');
    }
    out.extend_from_slice(b"\n\n\n"); // avance para cortar
    out.extend_from_slice(&[0x1D, 0x56, 0x00]); // GS V 0 - corte total
    out
}

impl Pos {
    /// Ticket en texto plano de 40 columnas (útil para impresoras térmicas).
    pub fn render_ticket(&self, sale_id: i64) -> Result<String> {
        let user = self.user()?;
        let conn = self.conn()?;
        ensure_can_view(&conn, &user, sale_id)?;
        let d = sale_detail(&conn, sale_id)?;
        let name = get_setting(&conn, "business_name")?.unwrap_or_default();
        let addr = get_setting(&conn, "business_address")?.unwrap_or_default();
        let phone = get_setting(&conn, "business_phone")?.unwrap_or_default();
        let footer = get_setting(&conn, "ticket_footer")?.unwrap_or_default();

        let mut out: Vec<String> = Vec::new();
        if !name.is_empty() {
            out.push(center(&name));
        }
        if !addr.is_empty() {
            out.push(center(&addr));
        }
        if !phone.is_empty() {
            out.push(center(&format!("Tel. {phone}")));
        }
        out.push(center(&"-".repeat(WIDTH)));
        out.push(format!("Folio:  {}", d.sale.folio));
        out.push(format!(
            "Fecha:  {}",
            d.sale
                .created_at
                .replace('T', " ")
                .chars()
                .take(19)
                .collect::<String>()
        ));
        if let Some(caj) = &d.sale.cashier {
            out.push(format!("Cajero: {caj}"));
        }
        if let Some(cli) = &d.sale.customer_name {
            out.push(format!("Cliente: {cli}"));
        }
        if d.sale.status == "cancelled" {
            out.push(center("*** CANCELADA ***"));
        }
        out.push(center(&"-".repeat(WIDTH)));
        for it in &d.items {
            out.push(it.name.clone());
            out.push(two_cols(
                &format!("  {} x {}", qty(it.quantity), money::fmt(it.unit_price)),
                &money::fmt(it.total),
            ));
        }
        out.push(center(&"-".repeat(WIDTH)));
        out.push(two_cols("Subtotal", &money::fmt(d.sale.subtotal)));
        if d.sale.discount > 0 {
            out.push(two_cols(
                "Descuento",
                &format!("-{}", money::fmt(d.sale.discount)),
            ));
        }
        out.push(two_cols("Impuestos", &money::fmt(d.sale.tax)));
        out.push(two_cols("TOTAL", &money::fmt(d.sale.total)));
        out.push(two_cols(
            &format!("Pago ({})", d.sale.payment_method),
            &money::fmt(d.sale.amount_paid),
        ));
        if d.sale.change_amount > 0 {
            out.push(two_cols("Cambio", &money::fmt(d.sale.change_amount)));
        }
        if !footer.is_empty() {
            out.push(center(&"-".repeat(WIDTH)));
            out.push(center(&footer));
        }
        out.push(String::new());
        Ok(out.join("\n"))
    }

    /// Ticket ESC/POS listo para enviar en modo RAW a una impresora térmica.
    /// Incluye inicialización, página CP437, el texto del ticket y corte.
    pub fn render_ticket_escpos(&self, sale_id: i64) -> Result<Vec<u8>> {
        let text = self.render_ticket(sale_id)?;
        Ok(escpos_wrap(&text))
    }

    /// Envía el ticket a `printer` y registra el resultado.
    ///
    /// El resultado de la venta no depende de la impresión: si la impresora falla, la venta sigue
    /// confirmada y aquí solo queda constancia del intento (para poder reintentar).
    pub fn print_sale<F>(&self, sale_id: i64, printer: F) -> Result<PrintJob>
    where
        F: FnOnce(&str) -> std::result::Result<(), String>,
    {
        let text = self.render_ticket(sale_id)?;
        let outcome = catch_unwind(AssertUnwindSafe(|| printer(&text)))
            .unwrap_or_else(|_| Err("La impresora falló de forma inesperada".to_string()));
        self.record_print(sale_id, outcome)
    }

    /// Igual que [`Pos::print_sale`], pero el escritor recibe los bytes ESC/POS ya codificados.
    ///
    /// Si el envío tuvo éxito pero **no** se pudo registrar en `print_jobs`, devuelve `Ok(None)`:
    /// el papel ya salió y no debe reintentarse (evita imprimir el ticket dos veces). Un fallo de
    /// envío sí se propaga como error para que la interfaz pueda ofrecer el diálogo del sistema.
    pub fn print_sale_escpos<F>(&self, sale_id: i64, printer: F) -> Result<Option<PrintJob>>
    where
        F: FnOnce(&[u8]) -> std::result::Result<(), String>,
    {
        let bytes = self.render_ticket_escpos(sale_id)?;
        let outcome = catch_unwind(AssertUnwindSafe(|| printer(&bytes)))
            .unwrap_or_else(|_| Err("La impresora falló de forma inesperada".to_string()));
        let sent = outcome.is_ok();
        match self.record_print(sale_id, outcome) {
            Ok(job) => Ok(Some(job)),
            Err(_) if sent => Ok(None),
            Err(e) => Err(e),
        }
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

#[cfg(test)]
mod tests {
    use super::{escpos_wrap, to_cp437};

    #[test]
    fn cp437_translitera_acentos_y_simbolos_comunes() {
        let bytes = to_cp437("Café Ñoño — $25");
        let text: String = bytes.iter().map(|&b| b as char).collect();
        // 'é' y 'ñ'/'Ñ' existen en CP437; guion largo se translitera a '-'
        assert!(bytes.contains(&0x82)); // é
        assert!(bytes.contains(&0xA5)); // Ñ
        assert!(bytes.contains(&0xA4)); // ñ
        assert!(text.contains("- $25"));
    }

    #[test]
    fn cp437_omite_caracteres_sin_equivalente() {
        let bytes = to_cp437("OK\u{1F600}");
        assert_eq!(bytes, b"OK");
    }

    #[test]
    fn escpos_incluye_inicializacion_pagina_y_corte() {
        let bytes = escpos_wrap("Hola");
        assert!(
            bytes.starts_with(&[0x1B, 0x40]),
            "debe inicializar la impresora"
        );
        assert!(
            bytes.windows(3).any(|w| w == [0x1B, 0x74, 0x00]),
            "debe seleccionar CP437"
        );
        assert!(
            bytes.windows(4).any(|w| w == b"Hola"),
            "debe incluir el texto"
        );
        assert!(
            bytes.ends_with(&[0x1D, 0x56, 0x00]),
            "debe terminar con el corte de papel"
        );
    }

    #[test]
    fn escpos_no_duplica_el_salto_final() {
        let con_salto = escpos_wrap("Hola\n");
        let sin_salto = escpos_wrap("Hola");
        assert_eq!(con_salto, sin_salto);
    }
}
