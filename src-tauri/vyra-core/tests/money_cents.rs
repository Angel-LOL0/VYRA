//! Etapa 1 del plan de estabilización: el dinero se guarda y calcula en centavos enteros.

mod common;
use common::*;
use vyra_core::*;
use rusqlite::Connection;
use tempfile::TempDir;

/// Columnas que representan dinero: todas deben ser INTEGER y contener solo enteros.
const MONEY_COLUMNS: [(&str, &str); 22] = [
    ("products", "price"),
    ("products", "cost"),
    ("cash_sessions", "opening_amount"),
    ("cash_sessions", "closing_amount"),
    ("cash_sessions", "expected_amount"),
    ("cash_sessions", "difference"),
    ("cash_movements", "amount"),
    ("sales", "subtotal"),
    ("sales", "discount"),
    ("sales", "tax"),
    ("sales", "total"),
    ("sales", "amount_paid"),
    ("sales", "change_amount"),
    ("sale_items", "unit_price"),
    ("sale_items", "unit_cost"),
    ("sale_items", "discount"),
    ("sale_items", "total"),
    ("payments", "amount"),
    ("payments", "tendered"),
    ("payments", "change_amount"),
    ("sales", "amount_paid"),
    ("sale_items", "total"),
];

fn assert_money_is_integer(path: &std::path::Path) {
    let conn = Connection::open(path).unwrap();
    for (t, col) in MONEY_COLUMNS {
        let ty: String = conn
            .query_row("SELECT type FROM pragma_table_info(?1) WHERE name = ?2", [t, col], |r| r.get(0))
            .unwrap();
        assert_eq!(ty, "INTEGER", "{t}.{col} debe declararse INTEGER");
        let bad: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM {t} WHERE typeof({col}) NOT IN ('integer','null')"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(bad, 0, "{t}.{col} contiene valores que no son enteros");
    }
}

// ─────────────────────────────── importes y cálculos ───────────────────────────────

#[test]
fn instalacion_nueva_usa_enteros_y_version_actual() {
    let env = install();
    assert_eq!(env.pos.schema_version().unwrap(), SCHEMA_VERSION);
    assert_eq!(SCHEMA_VERSION, 4);
    assert_money_is_integer(&env.db_path());
    let h = env.pos.migration_history().unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].0, SCHEMA_VERSION);
}

#[test]
fn centavos_exactos_en_sumas_que_con_float_fallan() {
    let env = install();
    let pos = &env.pos;
    // 0.10 + 0.20 ≠ 0.30 con float; con enteros sí
    let a = product(pos, "Diez", 0.10, 0.05, 100.0);
    let b = product(pos, "Veinte", 0.20, 0.10, 100.0);
    let nine = product(pos, "Noventa y nueve", 0.99, 0.50, 100.0);
    let uno = product(pos, "Uno", 0.01, 0.0, 100.0);
    pos.open_cash(c(0.01)).unwrap();
    let v = sell(pos, &[(a, 1.0), (b, 1.0)], "cash", 1.0);
    assert_eq!(v.sale.total, 30);
    assert_eq!(v.sale.change_amount, 70);
    // 3 × 0.99 = 2.97 y 7 × 0.01 = 0.07
    let v = sell(pos, &[(nine, 3.0), (uno, 7.0)], "card", 0.0);
    assert_eq!(v.sale.total, 297 + 7);
    assert_eq!(v.sale.subtotal + v.sale.tax, v.sale.total, "subtotal + impuesto = total, siempre exacto");
    // un solo centavo
    let v = sell(pos, &[(uno, 1.0)], "cash", 0.01);
    assert_eq!(v.sale.total, 1);
    assert_eq!(v.sale.change_amount, 0);
    assert_consistent(pos);
}

#[test]
fn descuento_reparte_sin_perder_centavos_y_el_pago_da_cambio_exacto() {
    let env = install();
    let pos = &env.pos;
    let p1 = product(pos, "A", 33.33, 10.0, 50.0);
    let p2 = product(pos, "B", 33.33, 10.0, 50.0);
    let p3 = product(pos, "C", 33.34, 10.0, 50.0);
    pos.open_cash(0).unwrap();
    let mut s = sale_input(pos, &[(p1, 1.0), (p2, 1.0), (p3, 1.0)], "cash", 100.0);
    s.discount = c(0.01);
    let v = pos.create_sale(s).unwrap();
    assert_eq!(v.sale.total, 9_999);
    assert_eq!(v.sale.discount, 1);
    assert_eq!(v.sale.change_amount, 1, "100.00 − 99.99 = 0.01");
    assert_eq!(v.sale.subtotal + v.sale.tax, v.sale.total);
    // descuento grande
    let mut s = sale_input(pos, &[(p1, 3.0)], "card", 0.0);
    s.discount = c(33.33);
    let v = pos.create_sale(s).unwrap();
    assert_eq!(v.sale.total, 3 * 3_333 - 3_333);
    // fracciones de cantidad: 0.5 × 33.33 = 16.665 → 16.67 (mitad hacia afuera)
    let kg = pos
        .save_product(ProductInput { name: "Granel".into(), price: c(33.33), tax_rate: 0.0, track_stock: true, active: true, stock: 10.0, ..Default::default() })
        .unwrap();
    let v = sell(pos, &[(kg, 0.5)], "card", 0.0);
    assert_eq!(v.sale.total, 1_667);
    assert_consistent(pos);
}

#[test]
fn arqueo_exacto_con_centavos_y_diferencia_de_un_centavo() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "X", 0.99, 0.5, 10.0);
    pos.open_cash(c(100.01)).unwrap();
    sell(pos, &[(p, 3.0)], "cash", 5.0); // +2.97
    pos.add_cash_movement("in", c(0.10), "cambio").unwrap();
    pos.add_cash_movement("out", c(0.07), "bolsas").unwrap();
    let s = pos.cash_summary(pos.get_cash_session().unwrap().unwrap().id).unwrap();
    assert_eq!(s.expected, 10_001 + 297 + 10 - 7);
    // un centavo de diferencia exige observación
    let err = pos.close_cash(s.expected - 1, None).unwrap_err();
    assert!(err.to_string().contains("-0.01"), "{err}");
    let closed = pos.close_cash(s.expected - 1, Some("faltó un centavo".into())).unwrap();
    assert_eq!(closed.session.difference, Some(-1));
    assert_consistent(pos);
}

#[test]
fn reportes_dashboard_y_ticket_con_importes_exactos() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Café", 99.99, 40.0, 10.0);
    pos.open_cash(0).unwrap();
    let v = sell(pos, &[(p, 2.0)], "cash", 300.0);
    assert_eq!(v.sale.total, 19_998);
    let ticket = pos.render_ticket(v.sale.id).unwrap();
    assert!(ticket.contains("199.98") && ticket.contains("99.99") && ticket.contains("100.02"), "{ticket}");
    let rep = pos.get_report(1).unwrap();
    assert_eq!(rep.totals.total, 19_998);
    assert_eq!(rep.by_payment[0].total, 19_998);
    assert_eq!(rep.top_products[0].total, 19_998);
    // utilidad estimada: neto de impuesto − costo (2 × 40.00)
    assert_eq!(rep.totals.profit, 19_998 - 2_758 - 8_000);
    let d = pos.get_dashboard().unwrap();
    assert_eq!(d.today_total, 19_998);
    assert_eq!(d.inventory_value, 8 * 4_000);
}

#[test]
fn repetir_un_cobro_idempotente_no_cambia_ningun_importe() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Z", 0.99, 0.5, 10.0);
    pos.open_cash(0).unwrap();
    let input = sale_input(pos, &[(p, 3.0)], "cash", 5.0);
    let a = pos.create_sale(input.clone()).unwrap();
    let b = pos.create_sale(input).unwrap();
    assert!(b.replayed);
    assert_eq!((a.sale.id, a.sale.total, a.sale.change_amount), (b.sale.id, b.sale.total, b.sale.change_amount));
    assert_eq!(env.count("sales"), 1);
    assert_eq!(env.count("payments"), 1);
    assert_eq!(pos.cash_summary(pos.get_cash_session().unwrap().unwrap().id).unwrap().cash_sales, 297);
}

#[test]
fn limites_de_importes_grandes_y_entradas_invalidas() {
    let env = install();
    let pos = &env.pos;
    let max = money::MAX_MONEY;
    let base = ProductInput { name: "Caro".into(), tax_rate: 16.0, track_stock: false, active: true, ..Default::default() };
    // el máximo se acepta; un centavo más, no; y los negativos tampoco
    let id = pos.save_product(ProductInput { price: max, ..base.clone() }).unwrap();
    assert!(pos.save_product(ProductInput { price: max + 1, name: "X".into(), ..base.clone() }).is_err());
    assert!(pos.save_product(ProductInput { price: -1, name: "Y".into(), ..base.clone() }).is_err());
    assert!(pos.save_product(ProductInput { price: i64::MAX, name: "W".into(), ..base.clone() }).is_err());
    assert!(pos.open_cash(max + 1).is_err());
    assert!(pos.open_cash(-1).is_err());
    pos.open_cash(max).unwrap();
    // vender 1 del máximo funciona; 2 supera el límite de la partida
    let mut s = sale_input(pos, &[(id, 1.0)], "card", 0.0);
    let v = pos.create_sale(s.clone()).unwrap();
    assert_eq!(v.sale.total, max);
    assert_eq!(v.sale.subtotal + v.sale.tax, max);
    s.client_token = token();
    s.items[0].quantity = 2.0;
    assert!(pos.create_sale(s.clone()).is_err(), "la partida supera el máximo");
    s.items[0].quantity = f64::NAN;
    assert!(pos.create_sale(s.clone()).is_err());
    s.items[0].quantity = 1.0;
    s.amount_paid = -5;
    s.payment_method = "cash".into();
    assert!(pos.create_sale(s.clone()).is_err());
    // varias partidas cuya suma supera el límite
    s.amount_paid = 0;
    s.payment_method = "card".into();
    s.items = vec![
        SaleItemInput { product_id: id, quantity: 1.0, unit_price: max, discount: 0 },
        SaleItemInput { product_id: id, quantity: 1.0, unit_price: max, discount: 0 },
    ];
    assert!(pos.create_sale(s).is_err(), "el total no puede superar el máximo");
    assert_eq!(env.count("sales"), 1);
    assert_consistent(pos);
}

#[test]
fn la_bitacora_muestra_importes_en_pesos_y_el_perfil_exporta_centavos() {
    let env = install();
    let pos = &env.pos;
    product(pos, "P", 25.99, 10.50, 3.0);
    pos.open_cash(c(500.5)).unwrap();
    let rows = pos.list_audit(None).unwrap();
    let open = rows.iter().find(|r| r.action == "cash.open").unwrap();
    assert!(open.summary.contains("$500.50"), "{}", open.summary);
    let profile = pos.export_profile().unwrap();
    assert_eq!(profile.version, 4);
    assert_eq!((profile.products[0].price, profile.products[0].cost), (2_599, 1_050));
}

#[test]
fn un_perfil_antiguo_con_decimales_se_importa_en_centavos() {
    let env = install();
    let pos = &env.pos;
    let json = r#"{"version":1,"products":[
        {"name":"Viejo A","price":25.99,"cost":0.1,"stock":2},
        {"name":"Viejo B","price":26,"cost":1e1,"stock":0},
        {"name":"Viejo C","price":0.07}]}"#;
    pos.import_profile(json).unwrap();
    let get = |n: &str| pos.list_products(None, false).unwrap().into_iter().find(|p| p.name == n).unwrap();
    assert_eq!((get("Viejo A").price, get("Viejo A").cost), (2_599, 10));
    assert_eq!((get("Viejo B").price, get("Viejo B").cost), (2_600, 1_000));
    assert_eq!(get("Viejo C").price, 7);
    assert!(pos.import_profile(r#"{"version":5}"#).is_err());
}

// ─────────────────────────────── migración v1 (REAL) → v2 (INTEGER) ───────────────────────────────

/// Base tal como la dejaba la versión anterior (v1, importes REAL en pesos) con datos de borde.
fn base_v1() -> TempDir {
    let dir = TempDir::new().unwrap();
    let conn = Connection::open(dir.path().join("pos.db")).unwrap();
    conn.execute_batch("PRAGMA journal_mode = WAL;").unwrap();
    conn.execute_batch(include_str!("common/v1_schema.sql")).unwrap();
    conn.execute_batch(
        r#"
        INSERT INTO products (id, sku, name, price, cost, stock, min_stock, tax_rate, track_stock) VALUES
            (1, 'A', 'Precio .99', 0.99, 0.10, 7, 1, 16, 1),
            (2, 'B', 'Veinticinco 99', 25.99, 12.5, 5, 1, 16, 1),
            (3, 'C', 'Fracción de centavo', 10.006, 3.334, 0, 0, 0, 0);
        INSERT INTO stock_movements (product_id, kind, quantity, note) VALUES (1,'initial',10,'Inventario inicial'),(2,'initial',5,'x');
        INSERT INTO cash_sessions (id, opened_at, closed_at, opening_amount, closing_amount, expected_amount, difference, status)
            VALUES (1, '2026-11-08 09:00:00', '2026-11-08 18:00:00', 100.10, 103.17, 103.17, 0.0, 'closed');
        INSERT INTO cash_movements (session_id, kind, amount, reason) VALUES (1, 'in', 0.10, 'cambio');
        INSERT INTO sales (id, folio, client_token, subtotal, discount, tax, total, payment_method, amount_paid, change_amount,
                           status, cash_session_id, created_at)
            VALUES (1, 'V-000001', 't1', 2.56, 0, 0.41, 2.97, 'cash', 5.0, 2.03, 'completed', 1, '2026-11-08 10:00:00');
        INSERT INTO sale_items (sale_id, product_id, name, quantity, unit_price, unit_cost, discount, tax_rate, total, tracked)
            VALUES (1, 1, 'Precio .99', 3, 0.99, 0.10, 0, 16, 2.97, 1);
        INSERT INTO payments (sale_id, method, amount, tendered, change_amount) VALUES (1, 'cash', 2.97, 5.0, 2.03);
        INSERT INTO stock_movements (product_id, sale_id, kind, quantity, note) VALUES (1, 1, 'sale', -3, 'Venta V-000001');
        PRAGMA user_version = 1;
        "#,
    )
    .unwrap();
    dir
}

#[test]
fn migra_v1_a_centavos_sin_perder_nada_y_deja_rastro() {
    let dir = base_v1();
    let pos = open_in(dir.path());

    // Copia previa verificable
    let copia = dir.path().join("pos.db.premigracion-v1");
    assert!(copia.exists());
    let old = Connection::open(&copia).unwrap();
    let total: f64 = old.query_row("SELECT total FROM sales WHERE id = 1", [], |r| r.get(0)).unwrap();
    assert_eq!(total, 2.97, "la copia conserva los datos originales (en pesos)");
    let ic: String = old.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    assert_eq!(ic, "ok");

    // Versión y esquema
    assert_eq!(pos.schema_version().unwrap(), 4);
    let hist = pos.migration_history().unwrap();
    assert_eq!(hist.iter().map(|h| h.0).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
    assert!(hist[1].3.contains("2 valor(es) con fracción de centavo"), "{:?}", hist[1]);
    assert_money_is_integer(&dir.path().join("pos.db"));

    // Datos exactos
    assert!(pos.needs_setup().unwrap());
    pos.setup_first_admin("admin", "Dueño", "contraseña-larga").unwrap();
    let sale = pos.get_sale(1).unwrap();
    assert_eq!((sale.sale.subtotal, sale.sale.tax, sale.sale.total, sale.sale.amount_paid, sale.sale.change_amount), (256, 41, 297, 500, 203));
    assert_eq!((sale.items[0].unit_price, sale.items[0].total), (99, 297));
    assert_eq!((sale.payments[0].amount, sale.payments[0].tendered, sale.payments[0].change_amount), (297, 500, 203));
    let productos = pos.list_products(None, true).unwrap();
    let get = |n: &str| productos.iter().find(|p| p.name == n).unwrap();
    assert_eq!((get("Precio .99").price, get("Precio .99").cost), (99, 10));
    assert_eq!((get("Veinticinco 99").price, get("Veinticinco 99").cost), (2_599, 1_250));
    assert_eq!((get("Fracción de centavo").price, get("Fracción de centavo").cost), (1_001, 333), "se redondea mitad hacia afuera");
    let caja = &pos.list_cash_sessions(None).unwrap()[0];
    assert_eq!((caja.opening_amount, caja.closing_amount, caja.expected_amount, caja.difference), (10_010, Some(10_317), Some(10_317), Some(0)));

    // Coherencia total (inventario, pagos, arqueo) y reportes
    assert_consistent(pos_ref(&pos));
    assert_eq!(pos.get_report(3650).unwrap().totals.total, 297);

    // Sigue funcionando: nueva caja, venta con la numeración que continúa, cierre
    pos.open_cash(0).unwrap();
    let v = sell(&pos, &[(1, 1.0)], "cash", 1.0);
    assert_eq!(v.sale.folio, "V-000002", "la numeración continúa");
    assert_eq!(v.sale.total, 99);
    pos.close_cash(99, None).unwrap();
    assert_consistent(pos_ref(&pos));

    // Reabrir no repite nada
    drop(pos);
    let pos2 = open_in(dir.path());
    assert_eq!(pos2.migration_history().unwrap().len(), 4);
    let n: i64 = Connection::open(dir.path().join("pos.db"))
        .unwrap()
        .query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'db.migrate'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
}

fn pos_ref(p: &Pos) -> &Pos {
    p
}

#[test]
fn si_la_migracion_falla_no_queda_nada_a_medias() {
    let dir = base_v1();
    // Un retiro de 0.001: al convertir quedaría en 0 centavos y viola CHECK (amount > 0)
    Connection::open(dir.path().join("pos.db"))
        .unwrap()
        .execute("INSERT INTO cash_movements (session_id, kind, amount, reason) VALUES (1,'out',0.001,'raro')", [])
        .unwrap();
    let err = Pos::open(&dir.path().join("pos.db"), None).err().expect("debía fallar");
    assert!(err.to_string().contains("no se pudo migrar"), "{err}");
    assert!(err.to_string().contains("premigracion-v1"), "el mensaje indica dónde está la copia: {err}");
    // Todo sigue como estaba: versión 1, importes REAL, sin tablas a medias
    let conn = Connection::open(dir.path().join("pos.db")).unwrap();
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(v, 1);
    let ty: String = conn.query_row("SELECT type FROM pragma_table_info('sales') WHERE name='total'", [], |r| r.get(0)).unwrap();
    assert_eq!(ty, "REAL");
    let total: f64 = conn.query_row("SELECT total FROM sales WHERE id=1", [], |r| r.get(0)).unwrap();
    assert_eq!(total, 2.97);
    let leftovers: i64 = conn
        .query_row("SELECT COUNT(*) FROM sqlite_master WHERE name LIKE '%__v1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(leftovers, 0);
    // Y una base de una versión futura se rechaza sin tocarla
    conn.execute_batch("PRAGMA user_version = 99;").unwrap();
    drop(conn);
    assert!(Pos::open(&dir.path().join("pos.db"), None).err().unwrap().to_string().contains("más nueva"));
}

#[test]
fn restaurar_un_respaldo_hecho_con_la_version_anterior_lo_migra() {
    // «Otra instalación» nueva restaura un respaldo v1 (importes REAL, ya con usuarios)
    let src = TempDir::new().unwrap();
    let conn = Connection::open(src.path().join("respaldo.db")).unwrap();
    conn.execute_batch(include_str!("common/v1_schema.sql")).unwrap();
    conn.execute_batch(
        r#"
        INSERT INTO users (id, username, display_name, password_hash, role) VALUES (1,'dueño','Dueño','x','admin');
        INSERT INTO products (id, sku, name, price, cost, stock, tax_rate, track_stock) VALUES (1,'A','Viejo',19.99,5.5,3,16,1);
        INSERT INTO stock_movements (product_id, kind, quantity) VALUES (1,'initial',3);
        PRAGMA user_version = 1;
        "#,
    )
    .unwrap();
    drop(conn);

    let dest = TempDir::new().unwrap();
    let pos = open_in(dest.path());
    pos.restore_backup(&src.path().join("respaldo.db")).unwrap();
    assert_eq!(pos.schema_version().unwrap(), 4);
    assert_money_is_integer(&dest.path().join("pos.db"));
    let c = Connection::open(dest.path().join("pos.db")).unwrap();
    let (p, k): (i64, i64) = c.query_row("SELECT price, cost FROM products WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((p, k), (1_999, 550));
}

#[test]
fn el_impuesto_se_calcula_sobre_el_importe_ya_descontado_y_por_tasa() {
    let env = install();
    let pos = &env.pos;
    let gravado = product(pos, "Gravado 16", 116.0, 50.0, 10.0);
    let exento = pos
        .save_product(ProductInput { name: "Exento".into(), price: c(100.0), tax_rate: 0.0, track_stock: true, stock: 10.0, active: true, ..Default::default() })
        .unwrap();
    pos.open_cash(0).unwrap();
    // solo gravado: 116.00 − 11.60 = 104.40 → impuesto incluido 14.40
    let mut s = sale_input(pos, &[(gravado, 1.0)], "card", 0.0);
    s.discount = c(11.60);
    let v = pos.create_sale(s).unwrap();
    assert_eq!((v.sale.total, v.sale.tax, v.sale.subtotal), (10_440, 1_440, 9_000));
    // mezcla de tasas: el descuento 21.60 se reparte 11.60 / 10.00 y solo la línea gravada lleva impuesto
    let mut s = sale_input(pos, &[(gravado, 1.0), (exento, 1.0)], "card", 0.0);
    s.discount = c(21.60);
    let v = pos.create_sale(s).unwrap();
    assert_eq!((v.sale.total, v.sale.tax, v.sale.subtotal), (19_440, 1_440, 18_000));
    assert_consistent(pos);
}

#[test]
fn el_efectivo_en_caja_no_puede_superar_el_maximo() {
    let env = install();
    let pos = &env.pos;
    pos.open_cash(money::MAX_MONEY - 100).unwrap();
    pos.add_cash_movement("in", 100, "justo en el límite").unwrap();
    let e = pos.add_cash_movement("in", 1, "un centavo de más").unwrap_err().to_string();
    assert!(e.contains("no puede superar"), "{e}");
    pos.add_cash_movement("out", 50, "retiro normal").unwrap(); // retirar siempre se puede
    let r = pos.close_cash(money::MAX_MONEY - 50, None).unwrap();
    assert_eq!(r.session.difference, Some(0));
    assert_consistent(pos);
}
