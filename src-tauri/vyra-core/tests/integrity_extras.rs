//! Pruebas adicionales: que el verificador de coherencia DETECTE descuadres reales y otras
//! reglas necesarias que no estaban en la lista mínima.

mod common;
use common::*;
use vyra_core::*;
use std::collections::HashMap;

/// Instalación con una caja cerrada (con ventas en efectivo y tarjeta) y verificación limpia.
fn con_historia() -> (Env, i64) {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Producto", 116.0, 60.0, 20.0);
    pos.open_cash(c(100.0)).unwrap();
    sell(pos, &[(p, 2.0)], "cash", 300.0);
    sell(pos, &[(p, 1.0)], "card", 0.0);
    pos.close_cash(c(100.0 + 232.0), None).unwrap();
    assert_consistent(pos);
    (env, p)
}

#[test]
fn la_verificacion_detecta_cada_tipo_de_descuadre() {
    // (descripción, SQL que corrompe a propósito, tipo de incidencia que debe aparecer)
    let casos: [(&str, &str, &str); 9] = [
        ("existencia alterada a mano", "UPDATE products SET stock = stock + 5", "stock"),
        ("existencia negativa", "UPDATE products SET stock = -3", "stock"),
        ("movimiento de inventario borrado", "DELETE FROM stock_movements WHERE kind = 'sale'", "sale.stock"),
        ("total de la venta alterado", "UPDATE sales SET total = total + 10", "sale.total"),
        ("partida alterada", "UPDATE sale_items SET total = total + 10", "sale.total"),
        ("pago distinto al total", "UPDATE payments SET amount = amount + 1", "sale.payment"),
        ("pago borrado", "DELETE FROM payments", "sale.payment"),
        ("venta sin caja", "UPDATE sales SET cash_session_id = NULL", "sale.session"),
        ("arqueo guardado alterado", "UPDATE cash_sessions SET expected_amount = expected_amount + 50", "cash.expected"),
    ];
    for (descripcion, sql, tipo) in casos {
        let (env, _) = con_historia();
        env.raw().execute_batch(&format!("PRAGMA foreign_keys=OFF; {sql};")).unwrap();
        let r = env.pos.verify_integrity().unwrap();
        assert!(!r.ok, "no detectó: {descripcion}");
        assert!(
            r.issues.iter().any(|i| i.kind == tipo),
            "{descripcion}: se esperaba «{tipo}», salió {:?}",
            r.issues.iter().map(|i| i.kind.clone()).collect::<Vec<_>>()
        );
    }

    // Diferencia de arqueo alterada
    let (env, _) = con_historia();
    env.raw().execute_batch("UPDATE cash_sessions SET difference = 99 WHERE status='closed'").unwrap();
    let r = env.pos.verify_integrity().unwrap();
    assert!(r.issues.iter().any(|i| i.kind == "cash.difference"));

    // Y un efectivo cobrado que desaparece de la caja tras cerrarla
    let (env, _) = con_historia();
    env.raw().execute_batch("UPDATE sales SET status='cancelled' WHERE payment_method='cash'").unwrap();
    let r = env.pos.verify_integrity().unwrap();
    assert!(!r.ok, "una venta cancelada por fuera del sistema debe delatarse");
}

#[test]
fn solo_una_caja_abierta_a_la_vez_incluso_a_nivel_de_base_de_datos() {
    let env = install();
    env.pos.open_cash(c(10.0)).unwrap();
    let r = env.raw().execute("INSERT INTO cash_sessions (opening_amount, status) VALUES (1, 'open')", []);
    assert!(r.is_err(), "el índice único debe impedir una segunda caja abierta");
}

#[test]
fn la_configuracion_inicial_solo_se_hace_una_vez() {
    let env = install();
    let e = env.pos.setup_first_admin("intruso", "Intruso", "contraseña-larga").unwrap_err();
    assert!(matches!(e, Error::Forbidden(_)), "{e:?}");
    assert!(!env.pos.needs_setup().unwrap());
}

#[test]
fn validaciones_de_datos() {
    let env = install();
    let pos = &env.pos;
    // contraseña corta / usuario duplicado
    let nuevo = |u: &str, pw: &str| UserInput { id: None, username: u.into(), display_name: u.into(), role: Role::Cashier, password: Some(pw.into()), active: true };
    assert!(pos.save_user(nuevo("luis", "corta")).is_err());
    assert!(pos.save_user(nuevo("ANA", "contraseña-larga")).is_err(), "usuario repetido sin importar mayúsculas");
    assert!(pos.save_user(UserInput { password: None, ..nuevo("pedro", "x") }).is_err(), "usuario nuevo sin contraseña");
    // contraseñas guardadas con hash, nunca en claro
    let hash: String = env.raw().query_row("SELECT password_hash FROM users WHERE username='ana'", [], |r| r.get(0)).unwrap();
    assert!(hash.starts_with("$argon2") && !hash.contains(CASHIER_PW));

    // productos
    let base = ProductInput { name: "X".into(), price: c(10.0), tax_rate: 16.0, track_stock: true, active: true, ..Default::default() };
    assert!(pos.save_product(ProductInput { price: c(-1.0), ..base.clone() }).is_err());
    assert!(pos.save_product(ProductInput { tax_rate: 150.0, ..base.clone() }).is_err());
    assert!(pos.save_product(ProductInput { name: "  ".into(), ..base.clone() }).is_err());
    let id = pos.save_product(ProductInput { sku: Some("A1".into()), ..base.clone() }).unwrap();
    assert!(pos.save_product(ProductInput { sku: Some("A1".into()), ..base.clone() }).is_err(), "SKU repetido");
    assert!(pos.get_product_by_code("A1").unwrap().is_some());
    assert!(pos.get_product_by_code("no-existe").unwrap().is_none());

    // ventas
    pos.open_cash(c(0.0)).unwrap();
    pos.adjust_stock(id, 5.0, "purchase", None).unwrap();
    let mut s = sale_input(pos, &[(id, 1.0)], "cheque", 10.0);
    assert!(pos.create_sale(s.clone()).is_err(), "método de pago inválido");
    s.payment_method = "cash".into();
    s.amount_paid = c(5.0);
    assert!(pos.create_sale(s.clone()).is_err(), "efectivo insuficiente");
    s.amount_paid = c(10.0);
    s.items[0].quantity = -1.0;
    assert!(pos.create_sale(s.clone()).is_err(), "cantidad negativa");
    s.items[0].quantity = 1.0;
    s.discount = c(999.0);
    assert!(pos.create_sale(s.clone()).is_err(), "descuento mayor al total");
    s.discount = c(0.0);
    s.items[0].product_id = 424242;
    assert!(pos.create_sale(s).is_err(), "producto inexistente");
    assert_eq!(env.count("sales"), 0);

    // ajustes
    assert!(pos.save_settings(HashMap::from([("default_tax".into(), "abc".into())])).is_err());
    assert!(pos.save_settings(HashMap::from([("clave_inventada".into(), "1".into())])).is_err());
    assert!(pos.save_settings(HashMap::from([("cashier_max_discount_pct".into(), "250".into())])).is_err());
    pos.save_settings(HashMap::from([("business_name".into(), "Mi Tienda".into())])).unwrap();
    assert_eq!(pos.get_settings().unwrap()["business_name"], "Mi Tienda");

    // inventario
    assert!(pos.adjust_stock(id, 0.0, "purchase", None).is_err());
    assert!(pos.adjust_stock(id, 1000.0, "waste", None).is_err(), "no puede quedar negativo");
    assert!(pos.adjust_stock(id, 1.0, "regalo", None).is_err());
}

#[test]
fn un_administrador_si_puede_cambiar_precio_y_descontar_por_linea() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Mueble", 1000.0, 400.0, 3.0);
    pos.open_cash(c(0.0)).unwrap();
    let mut s = sale_input(pos, &[(p, 1.0)], "cash", 2000.0);
    s.items[0].unit_price = c(900.0); // precio negociado
    s.items[0].discount = c(50.0);
    s.discount = c(100.0); // más del 10 % global: un admin no tiene tope
    let v = pos.create_sale(s).unwrap();
    approx(v.sale.total, 900.0 - 50.0 - 100.0);
    assert_consistent(pos);
}

#[test]
fn los_respaldos_automaticos_se_rotan() {
    let env = install();
    let dir = env.backup_dir();
    for i in 0..20 {
        std::fs::write(dir.join(format!("pos-auto-2020010100{i:04}.db")), b"viejo").unwrap();
    }
    let nuevo = env.pos.auto_backup().unwrap();
    assert!(nuevo.exists());
    let autos = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("pos-auto-")).count();
    assert_eq!(autos, 14, "solo se conservan los 14 más recientes");
    assert!(nuevo.exists(), "el respaldo recién hecho no se borra");
    // el respaldo recién hecho es restaurable
    let dir_b = tempfile::TempDir::new().unwrap();
    let b = open_in(dir_b.path());
    b.restore_backup(&nuevo).unwrap();
    admin(&b);
    assert_consistent(&b);
}

#[test]
fn los_datos_sobreviven_a_cerrar_y_reabrir_la_aplicacion() {
    let (env, p) = con_historia();
    let dir = env.dir.path().to_path_buf();
    let Env { dir: tmp, pos } = env;
    drop(pos);
    let pos = open_in(&dir);
    assert!(pos.current_user().is_none(), "la sesión no persiste: hay que iniciar sesión");
    admin(&pos);
    assert_eq!(stock_of(&pos, p), 17.0);
    assert_eq!(pos.list_sales(None, None, None).unwrap().len(), 2);
    assert_consistent(&pos);
    drop(tmp);
}
