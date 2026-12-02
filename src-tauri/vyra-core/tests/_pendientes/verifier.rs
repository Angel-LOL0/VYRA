//! "Comprobar que todos los movimientos coinciden" solo sirve si el verificador SÍ detecta
//! discrepancias. Aquí se corrompe la base a propósito, por fuera del núcleo, y se exige que
//! cada tipo de manipulación sea detectado.
mod common;
use common::*;

/// Instalación con una venta en efectivo y una caja cerrada, coherente y verificada.
fn base() -> Env {
    let env = install();
    let p = product(&env.pos, "Producto", "P", 116.0, 50.0, 20.0);
    env.pos.open_cash(100.0).unwrap();
    env.pos.create_sale(sale("v1", &[(p, 2.0, 116.0)], "cash", 300.0)).unwrap();
    env.pos.close_cash(332.0, None).unwrap();
    assert_coherent(&env.pos);
    env
}

fn tamper(env: &Env, sql: &str) {
    let conn = rusqlite::Connection::open(env.db_path()).unwrap();
    conn.execute_batch(sql).unwrap();
}

fn kinds(env: &Env) -> Vec<String> {
    let r = env.pos.verify_integrity().unwrap();
    assert!(!r.ok, "la manipulación NO fue detectada");
    r.issues.into_iter().map(|i| i.kind).collect()
}

#[test]
fn detecta_existencias_alteradas_a_mano() {
    let env = base();
    tamper(&env, "UPDATE products SET stock = stock + 5");
    assert!(kinds(&env).contains(&"stock".to_string()));
}

#[test]
fn detecta_un_movimiento_de_inventario_borrado() {
    let env = base();
    tamper(&env, "DELETE FROM stock_movements WHERE kind = 'sale'");
    let k = kinds(&env);
    assert!(k.contains(&"stock".to_string()) && k.contains(&"sale.stock".to_string()), "{k:?}");
}

#[test]
fn detecta_un_pago_alterado_o_faltante() {
    let env = base();
    tamper(&env, "UPDATE payments SET amount = amount - 10");
    assert!(kinds(&env).contains(&"sale.payment".to_string()));
    tamper(&env, "UPDATE payments SET amount = amount + 10; DELETE FROM payments");
    assert!(kinds(&env).contains(&"sale.payment".to_string()), "venta sin pago");
}

#[test]
fn detecta_un_total_de_venta_alterado() {
    let env = base();
    tamper(&env, "UPDATE sales SET total = total + 50");
    let k = kinds(&env);
    assert!(k.contains(&"sale.total".to_string()), "{k:?}");
}

#[test]
fn detecta_un_arqueo_alterado() {
    let env = base();
    tamper(&env, "UPDATE cash_sessions SET expected_amount = expected_amount + 20");
    assert!(kinds(&env).contains(&"cash.expected".to_string()));
    tamper(&env, "UPDATE cash_sessions SET expected_amount = expected_amount - 20, difference = 99");
    assert!(kinds(&env).contains(&"cash.difference".to_string()));
}

#[test]
fn detecta_una_venta_agregada_a_una_caja_cerrada() {
    let env = base();
    // Alguien "mete" una venta en efectivo a la caja ya cerrada para descuadrarla
    tamper(
        &env,
        "INSERT INTO sales (folio, subtotal, total, payment_method, amount_paid, status, cash_session_id) \
         VALUES ('V-FAKE', 100, 100, 'cash', 100, 'completed', 1)",
    );
    let k = kinds(&env);
    assert!(k.contains(&"cash.expected".to_string()), "{k:?}");
}

#[test]
fn detecta_referencias_rotas() {
    let env = base();
    tamper(&env, "PRAGMA foreign_keys = OFF; DELETE FROM products;");
    let k = kinds(&env);
    assert!(k.contains(&"foreign_key".to_string()), "{k:?}");
}
