//! Dinero en unidades mínimas (centavos): `i64`, sin `float`.
//!
//! * `$25.99` se guarda como `2599`. La conversión a texto solo ocurre al presentar (tickets,
//!   bitácora, mensajes) con [`fmt`]; la interfaz hace lo mismo con sus propias funciones.
//! * Regla de redondeo (única en todo el sistema): **mitad hacia afuera de cero**
//!   (0.5 c → 1 c, −0.5 c → −1 c).
//! * Las cantidades físicas (`quantity`, `stock`) NO son dinero y siguen siendo `f64`.

use crate::Result;

/// Importe máximo admitido en una sola cifra: 999 999 999.99 (en centavos).
pub const MAX_MONEY: i64 = 99_999_999_999;
/// Cantidad máxima por partida (evita desbordes y pérdida de precisión al multiplicar).
pub const MAX_QTY: f64 = 1_000_000.0;

/// `n / d` redondeado a entero, mitad hacia afuera de cero. `d` debe ser > 0.
/// Se usa `i128` para que `n` no desborde al multiplicar por una tasa impositiva.
fn round_div_i128(n: i128, d: i128) -> i128 {
    debug_assert!(d > 0);
    let (q, r) = (n / d, n % d);
    if r.abs() * 2 >= d {
        q + n.signum()
    } else {
        q
    }
}

/// Valida que un importe de entrada sea no negativo y esté dentro del límite.
pub(crate) fn check(v: i64, what: &str) -> Result<i64> {
    if !(0..=MAX_MONEY).contains(&v) {
        return Err(format!("{what} fuera de rango (0 a {})", fmt(MAX_MONEY)).into());
    }
    Ok(v)
}

/// `cents × quantity` redondeado a centavos (mitad hacia afuera de cero).
/// La cantidad es física (puede ser fraccionaria: 0.5 kg).
pub(crate) fn mul_qty(cents: i64, qty: f64) -> Result<i64> {
    if !qty.is_finite() || qty <= 0.0 || qty > MAX_QTY {
        return Err("Cantidad no válida".into());
    }
    let v = (cents as f64 * qty).round();
    if v > MAX_MONEY as f64 {
        return Err(format!(
            "El importe de la partida supera el máximo permitido ({})",
            fmt(MAX_MONEY)
        )
        .into());
    }
    Ok(v as i64)
}

/// Porcentaje (p. ej. 16 ó 8.5) → puntos base (1600 ó 850). Es la única conversión desde
/// `f64`, y es de una configuración, no de un importe. Valida el rango para no saturar a
/// `i64::MAX` ni convertir una tasa negativa en un denominador inválido.
pub(crate) fn rate_bp(rate: f64) -> Result<i64> {
    if !rate.is_finite() || !(0.0..=100.0).contains(&rate) {
        return Err("La tasa de impuesto debe estar entre 0 y 100".into());
    }
    Ok((rate * 100.0).round() as i64)
}

/// Impuesto contenido en un importe que ya lo incluye: `net − net/(1+rate)`.
/// Devuelve error si los puntos base están fuera de rango (incluidos los que vienen de una
/// base de datos anterior o editada a mano).
pub(crate) fn tax_included(amount: i64, bp: i64) -> Result<i64> {
    if !(0..=10_000).contains(&bp) {
        return Err("La tasa de impuesto no es válida".into());
    }
    Ok(round_div_i128(amount as i128 * bp as i128, (10_000 + bp) as i128) as i64)
}

/// Reparte `discount` entre partidas en proporción a su importe, sin perder ni inventar
/// centavos (método del mayor resto): la suma de los repartos es EXACTAMENTE `discount`.
pub(crate) fn allocate(discount: i64, amounts: &[i64]) -> Vec<i64> {
    let gross: i64 = amounts.iter().sum();
    if gross <= 0 || discount <= 0 {
        return vec![0; amounts.len()];
    }
    let mut shares: Vec<(i64, i64)> = amounts // (parte entera, resto)
        .iter()
        .map(|a| {
            let n = discount as i128 * *a as i128;
            ((n / gross as i128) as i64, (n % gross as i128) as i64)
        })
        .collect();
    let mut left = discount - shares.iter().map(|s| s.0).sum::<i64>();
    let mut order: Vec<usize> = (0..amounts.len()).collect();
    order.sort_by(|&a, &b| shares[b].1.cmp(&shares[a].1).then(a.cmp(&b)));
    for i in order {
        if left == 0 {
            break;
        }
        shares[i].0 += 1;
        left -= 1;
    }
    shares.into_iter().map(|s| s.0).collect()
}

/// `2599` → `"25.99"`, `-5` → `"-0.05"`.
pub fn fmt(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let a = cents.unsigned_abs();
    format!("{sign}{}.{:02}", a / 100, a % 100)
}

/// Igual que [`fmt`] pero con signo explícito: `+0.00`, `-34.50`.
pub(crate) fn fmt_signed(cents: i64) -> String {
    if cents < 0 {
        fmt(cents)
    } else {
        format!("+{}", fmt(cents))
    }
}

/// Texto decimal → centavos, sin pasar por `float`: `"25.99"` → 2599, `"25.9"` → 2590,
/// `"26"` → 2600, `"25.995"` → 2600 (redondea mitad hacia afuera). `None` si no es un número.
pub fn parse(text: &str) -> Option<i64> {
    let t = text.trim();
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let (int, frac) = t.split_once('.').unwrap_or((t, ""));
    if int.is_empty() && frac.is_empty() {
        return None;
    }
    if !int.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        // notación científica u otros: último recurso (solo importaciones de perfiles antiguos)
        let f: f64 = text.trim().parse().ok()?;
        let cents = (f * 100.0).round();
        // La conversión `f64 -> i64` satura en Rust; sin este control "1e308" se convierte
        // en i64::MAX en lugar de rechazarse.
        if !cents.is_finite() || cents.abs() > MAX_MONEY as f64 {
            return None;
        }
        return Some(cents as i64);
    }
    let int: i64 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let mut digits = frac.chars();
    let c1 = digits.next().map_or(0, |c| c as i64 - '0' as i64);
    let c2 = digits.next().map_or(0, |c| c as i64 - '0' as i64);
    let round_up = digits.next().map_or(false, |c| c >= '5');
    let v = int
        .checked_mul(100)?
        .checked_add(c1 * 10 + c2)?
        .checked_add(round_up as i64)?;
    let v = if neg { -v } else { v };
    if v.abs() > MAX_MONEY {
        return None;
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redondeo_mitad_hacia_afuera() {
        assert_eq!(round_div_i128(5, 10), 1);
        assert_eq!(round_div_i128(-5, 10), -1);
        assert_eq!(round_div_i128(4, 10), 0);
        assert_eq!(round_div_i128(14, 10), 1);
        assert_eq!(round_div_i128(15, 10), 2);
    }

    #[test]
    fn formato_y_lectura_son_inversos() {
        for c in [0, 1, 9, 10, 99, 100, 101, 2599, 123_456_789, -5, -2599] {
            assert_eq!(parse(&fmt(c)), Some(c), "{c}");
        }
        assert_eq!(fmt(-5), "-0.05");
        assert_eq!(parse("25.9"), Some(2590));
        assert_eq!(parse("26"), Some(2600));
        assert_eq!(parse("25.995"), Some(2600));
        assert_eq!(parse("0.1"), Some(10));
        assert_eq!(parse("abc"), None);
        assert_eq!(parse("1e2"), Some(10_000));
        assert_eq!(parse("1e308"), None);
        assert_eq!(parse("-1e308"), None);
        assert_eq!(parse("1000000000000"), None);
        assert_eq!(fmt_signed(0), "+0.00");
    }

    #[test]
    fn reparto_de_descuento_suma_exacto() {
        let a = [333, 333, 334];
        let s = allocate(100, &a);
        assert_eq!(s.iter().sum::<i64>(), 100);
        assert_eq!(allocate(0, &a), vec![0, 0, 0]);
        // muchos casos: nunca se pierde ni sobra un centavo
        for d in 0..=1020 {
            assert_eq!(allocate(d, &[1, 7, 13, 999]).iter().sum::<i64>(), d);
        }
    }

    #[test]
    fn impuesto_incluido() {
        // 116.00 con 16 % → 16.00 de impuesto
        assert_eq!(tax_included(11_600, rate_bp(16.0).unwrap()).unwrap(), 1_600);
        // 0.10 con 16 % → 0.0138 → 0.01
        assert_eq!(tax_included(10, 1600).unwrap(), 1);
        assert_eq!(tax_included(12_345, 0).unwrap(), 0);
        // Tasas imposibles (p. ej. una BD v1 editada a mano) dan error, no panic.
        assert!(rate_bp(-100.0).is_err());
        assert!(rate_bp(f64::NAN).is_err());
        assert!(tax_included(100, -10_000).is_err());
        assert!(tax_included(100, i64::MAX).is_err());
        // Producto cercano al límite: antes desbordaba i64.
        assert_eq!(tax_included(MAX_MONEY, 10_000).unwrap(), 50_000_000_000);
    }

    #[test]
    fn multiplicacion_por_cantidad() {
        assert_eq!(mul_qty(1999, 3.0).unwrap(), 5997);
        assert_eq!(mul_qty(1999, 0.5).unwrap(), 1000); // 999.5 → 1000
        assert!(mul_qty(MAX_MONEY, 2.0).is_err());
        assert!(mul_qty(100, f64::NAN).is_err());
        assert!(mul_qty(100, 0.0).is_err());
    }
}
