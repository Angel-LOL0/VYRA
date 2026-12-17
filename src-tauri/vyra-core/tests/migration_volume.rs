//! Migración v1 (REAL, pesos) → v2 (centavos) con volumen y valores de borde:
//! cada importe se compara contra un cálculo independiente hecho con aritmética entera.
mod common;
use common::*;
use rusqlite::Connection;
use tempfile::TempDir;

/// Generador determinista (sin dependencias).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

#[test]
fn migra_miles_de_ventas_con_centavos_sin_perder_ni_un_centavo() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("pos.db");
    let mut rng = Lcg(42);
    // (id, centavos reales que se guardaron como REAL en pesos)
    let mut sales: Vec<(i64, i64)> = Vec::new();
    {
        let mut conn = Connection::open(&path).unwrap();
        conn.execute_batch("PRAGMA journal_mode = WAL;").unwrap();
        conn.execute_batch(include_str!("common/v1_schema.sql")).unwrap();
        conn.execute("INSERT INTO cash_sessions (id, opened_at, opening_amount, status) VALUES (1,'2026-11-01 08:00:00',0,'open')", []).unwrap();
        conn.execute("INSERT INTO products (id, name, price, cost, stock, track_stock) VALUES (1,'P',1,1,0,0)", []).unwrap();
        let tx = conn.transaction().unwrap();
        for id in 1..=5000i64 {
            // Incluye .01, .10, .99, valores grandes (hasta ~$999,999.99) y tickets de $0.01
            let cents = match id % 5 {
                0 => 1 + (rng.next() % 100) as i64,
                1 => 99 + 100 * (rng.next() % 5000) as i64,
                2 => 10 + 100 * (rng.next() % 90) as i64,
                3 => (rng.next() % 99_999_999) as i64 + 1,
                _ => 100 * (rng.next() % 1000) as i64 + 1,
            };
            let pesos = cents as f64 / 100.0; // exactamente como lo guardaba la versión anterior
            tx.execute(
                "INSERT INTO sales (id, folio, client_token, subtotal, discount, tax, total, payment_method, amount_paid, change_amount, status, cash_session_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, 0, 0, ?4, 'card', ?4, 0, 'completed', 1, '2026-11-01 10:00:00')",
                rusqlite::params![id, format!("V-{id:06}"), format!("t{id}"), pesos],
            ).unwrap();
            tx.execute(
                "INSERT INTO sale_items (sale_id, product_id, name, quantity, unit_price, unit_cost, discount, tax_rate, total, tracked) VALUES (?1,1,'P',1,?2,0,0,0,?2,0)",
                rusqlite::params![id, pesos],
            ).unwrap();
            tx.execute("INSERT INTO payments (sale_id, method, amount, tendered, change_amount) VALUES (?1,'card',?2,?2,0)", rusqlite::params![id, pesos]).unwrap();
            sales.push((id, cents));
        }
        tx.commit().unwrap();
        conn.execute_batch("PRAGMA user_version = 1;").unwrap();
    }
    let expected_total: i64 = sales.iter().map(|s| s.1).sum();

    let pos = open_in(dir.path());
    assert_eq!(pos.schema_version().unwrap(), vyra_core::SCHEMA_VERSION);

    let raw = Connection::open(&path).unwrap();
    // Cada venta, cada partida y cada pago: el entero exacto esperado
    let mut stmt = raw.prepare("SELECT id, total, subtotal, amount_paid, typeof(total) FROM sales ORDER BY id").unwrap();
    let rows: Vec<(i64, i64, i64, i64, String)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).unwrap().map(|r| r.unwrap()).collect();
    assert_eq!(rows.len(), 5000);
    for ((id, cents), (rid, total, sub, paid, ty)) in sales.iter().zip(&rows) {
        assert_eq!(id, rid);
        assert_eq!((*total, *sub, *paid), (*cents, *cents, *cents), "venta {id}");
        assert_eq!(ty, "integer");
    }
    let (items, pays): (i64, i64) = raw
        .query_row("SELECT (SELECT SUM(total) FROM sale_items), (SELECT SUM(amount) FROM payments)", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!((items, pays), (expected_total, expected_total));
    let sum_sales: i64 = raw.query_row("SELECT SUM(total) FROM sales", [], |r| r.get(0)).unwrap();
    assert_eq!(sum_sales, expected_total);

    // La app puede leerlo y verificarlo
    pos.setup_first_admin("admin", "Dueño", "contraseña-larga").unwrap();
    let r = pos.verify_integrity().unwrap();
    assert_eq!(r.checked_sales, 5000);
    // El historial migrado queda registrado (una sola vez)
    assert_eq!(pos.migration_history().unwrap().iter().map(|h| h.0).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
}
