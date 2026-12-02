//! Abrir una base de datos creada por la versión ANTERIOR de la app (sin usuarios, pagos,
//! bitácora ni las columnas nuevas) no debe fallar ni perder datos.

mod common;
use common::*;
use vyra_core::*;
use tempfile::TempDir;

/// Esquema EXACTO de la primera versión de la app (tal como lo creaba su `db.rs`).
const V1_SCHEMA: &str = r#"
CREATE TABLE categories (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE);
CREATE TABLE products (
    id INTEGER PRIMARY KEY AUTOINCREMENT, sku TEXT UNIQUE, barcode TEXT UNIQUE, name TEXT NOT NULL,
    category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL, price REAL NOT NULL DEFAULT 0,
    cost REAL NOT NULL DEFAULT 0, stock REAL NOT NULL DEFAULT 0, min_stock REAL NOT NULL DEFAULT 0,
    tax_rate REAL NOT NULL DEFAULT 16, track_stock INTEGER NOT NULL DEFAULT 1, active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')));
CREATE TABLE customers (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, phone TEXT, email TEXT, address TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')));
CREATE TABLE cash_sessions (id INTEGER PRIMARY KEY AUTOINCREMENT, opened_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
    closed_at TEXT, opening_amount REAL NOT NULL DEFAULT 0, closing_amount REAL, expected_amount REAL,
    status TEXT NOT NULL DEFAULT 'open', note TEXT);
CREATE TABLE cash_movements (id INTEGER PRIMARY KEY AUTOINCREMENT, session_id INTEGER NOT NULL REFERENCES cash_sessions(id),
    kind TEXT NOT NULL CHECK (kind IN ('in','out')), amount REAL NOT NULL, reason TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')));
CREATE TABLE sales (id INTEGER PRIMARY KEY AUTOINCREMENT, folio TEXT NOT NULL DEFAULT '',
    customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL, subtotal REAL NOT NULL DEFAULT 0,
    discount REAL NOT NULL DEFAULT 0, tax REAL NOT NULL DEFAULT 0, total REAL NOT NULL DEFAULT 0,
    payment_method TEXT NOT NULL, amount_paid REAL NOT NULL DEFAULT 0, change_amount REAL NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'completed', cash_session_id INTEGER REFERENCES cash_sessions(id), note TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')));
CREATE TABLE sale_items (id INTEGER PRIMARY KEY AUTOINCREMENT, sale_id INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
    product_id INTEGER REFERENCES products(id) ON DELETE SET NULL, name TEXT NOT NULL, quantity REAL NOT NULL,
    unit_price REAL NOT NULL, unit_cost REAL NOT NULL DEFAULT 0, discount REAL NOT NULL DEFAULT 0,
    tax_rate REAL NOT NULL DEFAULT 0, total REAL NOT NULL);
CREATE TABLE stock_movements (id INTEGER PRIMARY KEY AUTOINCREMENT, product_id INTEGER NOT NULL REFERENCES products(id),
    kind TEXT NOT NULL, quantity REAL NOT NULL, note TEXT, created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')));
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE INDEX idx_sales_created ON sales(created_at);
CREATE INDEX idx_sales_session ON sales(cash_session_id);
CREATE INDEX idx_items_sale ON sale_items(sale_id);
CREATE INDEX idx_stockmov_prod ON stock_movements(product_id);
CREATE INDEX idx_products_name ON products(name);
INSERT INTO settings (key, value) VALUES ('business_name','Tienda Vieja'),('currency','MXN'),('default_tax','16'),
    ('business_address',''),('business_phone',''),('ticket_footer','Gracias');
"#;

/// Datos como los dejaba la app anterior: stock 10, venta V-000001 (2 uds, efectivo), venta
/// V-000002 de 1 ud que se canceló (con su devolución), caja cerrada con arqueo y un servicio.
const V1_DATA: &str = r#"
INSERT INTO categories (name) VALUES ('Bebidas');
INSERT INTO products (id, sku, name, category_id, price, cost, stock, min_stock, tax_rate, track_stock)
    VALUES (1, 'COLA', 'Refresco', 1, 116, 60, 8, 2, 16, 1), (2, 'SRV', 'Servicio técnico', NULL, 200, 0, 0, 0, 16, 0);
INSERT INTO customers (name, phone) VALUES ('Cliente Antiguo', '555');
INSERT INTO cash_sessions (id, opened_at, closed_at, opening_amount, closing_amount, expected_amount, status)
    VALUES (1, '2026-11-08 09:00:00', '2026-11-08 18:00:00', 500, 732, 732, 'closed');
INSERT INTO sales (id, folio, subtotal, discount, tax, total, payment_method, amount_paid, change_amount, status, cash_session_id, created_at)
    VALUES (1, 'V-000001', 200, 0, 32, 232, 'cash', 300, 68, 'completed', 1, '2026-11-08 10:00:00'),
           (2, 'V-000002', 100, 0, 16, 116, 'card', 116, 0, 'cancelled', 1, '2026-11-08 11:00:00');
INSERT INTO sale_items (sale_id, product_id, name, quantity, unit_price, unit_cost, tax_rate, total) VALUES
    (1, 1, 'Refresco', 2, 116, 60, 16, 232), (2, 1, 'Refresco', 1, 116, 60, 16, 116);
INSERT INTO stock_movements (product_id, kind, quantity, note) VALUES
    (1, 'initial', 10, 'Inventario inicial'),
    (1, 'sale', -2, 'Venta V-000001'),
    (1, 'sale', -1, 'Venta V-000002'),
    (1, 'return', 1, 'Cancelación venta V-000002');
"#;

fn base_antigua() -> TempDir {
    let dir = TempDir::new().unwrap();
    let conn = rusqlite::Connection::open(dir.path().join("pos.db")).unwrap();
    conn.execute_batch("PRAGMA journal_mode = WAL;").unwrap(); // la v1 también usaba WAL
    conn.execute_batch(V1_SCHEMA).unwrap();
    conn.execute_batch(V1_DATA).unwrap();
    dir
}

#[test]
fn abre_y_migra_una_base_de_la_version_anterior_sin_perder_datos() {
    let dir = base_antigua();
    // Antes del arreglo esto fallaba con «no such column: user_id»
    let pos = open_in(dir.path());

    // Se dejó una copia previa a la migración
    assert!(dir.path().join("pos.db.premigracion-v0").exists(), "debe guardarse copia antes de migrar");

    // No había usuarios: configuración inicial normal, y los datos antiguos siguen ahí
    assert!(pos.needs_setup().unwrap());
    pos.setup_first_admin("admin", "Dueño", "contraseña-larga").unwrap();
    let productos = pos.list_products(None, true).unwrap();
    assert_eq!(productos.len(), 2);
    let cola = productos.iter().find(|p| p.name == "Refresco").unwrap();
    assert_eq!(cola.stock, 8.0);
    assert_eq!(cola.category_name.as_deref(), Some("Bebidas"));
    assert_eq!(pos.get_settings().unwrap()["business_name"], "Tienda Vieja");
    assert_eq!(pos.list_customers(None).unwrap().len(), 1);

    // Historial intacto, con su pago reconstruido
    let ventas = pos.list_sales(None, None, None).unwrap();
    assert_eq!(ventas.len(), 2);
    let v1 = pos.get_sale(1).unwrap();
    assert_eq!(v1.sale.total, 23_200, "232.00 → 23200 centavos");
    assert_eq!(v1.payments.len(), 1, "el pago de la venta antigua se reconstruyó");
    assert_eq!(v1.payments[0].tendered, 30_000);
    assert_eq!(pos.get_sale(2).unwrap().sale.status, "cancelled");

    // La verificación de coherencia da por buenos los datos antiguos (inventario, pagos, arqueo)
    let r = pos.verify_integrity().unwrap();
    assert!(r.ok, "datos migrados incoherentes: {:#?}", r.issues);
    assert_eq!((r.checked_sales, r.checked_sessions), (2, 1));
    let caja = pos.list_cash_sessions(None).unwrap();
    assert_eq!(caja[0].difference, Some(0));

    // La app nueva funciona sobre la base migrada: caja, venta, servicio sin inventario, cierre
    pos.open_cash(c(100.0)).unwrap();
    let v = sell(&pos, &[(cola.id, 1.0), (2, 1.0)], "cash", 400.0);
    approx(v.sale.total, 316.0);
    assert_eq!(stock_of(&pos, cola.id), 7.0);
    pos.close_cash(c(100.0 + 316.0), None).unwrap();
    assert_consistent(&pos);

    // Reabrir es idempotente (no vuelve a migrar ni duplica pagos)
    drop(pos);
    let pos2 = open_in(dir.path());
    pos2.login("admin", "contraseña-larga").unwrap();
    assert_eq!(pos2.get_sale(1).unwrap().payments.len(), 1);
    let n: i64 = rusqlite::Connection::open(dir.path().join("pos.db"))
        .unwrap()
        .query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'db.migrate'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1, "la migración se registra una sola vez");
    assert_consistent(&pos2);
}

#[test]
fn una_base_antigua_con_varias_cajas_abiertas_se_migra() {
    let dir = base_antigua();
    // La versión anterior no lo impedía a nivel de base de datos
    rusqlite::Connection::open(dir.path().join("pos.db"))
        .unwrap()
        .execute_batch(
            "INSERT INTO cash_sessions (opened_at, opening_amount, status) VALUES ('2026-11-09 08:00:00', 10, 'open'),
             ('2026-11-09 09:00:00', 20, 'open');",
        )
        .unwrap();
    let pos = open_in(dir.path());
    pos.setup_first_admin("admin", "Dueño", "contraseña-larga").unwrap();
    let abiertas = pos.list_cash_sessions(None).unwrap().into_iter().filter(|s| s.status == "open").count();
    assert_eq!(abiertas, 1, "solo queda abierta la más reciente");

    // Antes del arreglo esas cajas quedaban «cerradas» sin closing/expected/difference y
    // verify_integrity reportaba `cash.closing` justo después de migrar.
    let sesiones = pos.list_cash_sessions(None).unwrap();
    let auto = sesiones
        .iter()
        .filter(|s| s.note.as_deref().unwrap_or("").contains("cerrada automáticamente al migrar"))
        .collect::<Vec<_>>();
    assert_eq!(auto.len(), 1, "se cerró la caja sobrante (quedó abierta la más reciente)");
    for s in auto {
        assert!(s.expected_amount.is_some() && s.closing_amount.is_some(), "caja #{} sin arqueo", s.id);
        assert_eq!(s.difference, Some(0), "caja #{} con diferencia", s.id);
    }
    let r = pos.verify_integrity().unwrap();
    assert!(r.ok, "la migración dejó cajas incoherentes: {:#?}", r.issues);
}

#[test]
fn un_formato_irreconocible_da_un_error_claro_y_no_modifica_nada() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("pos.db");
    {
        // «payments» con otra forma: no es migrable
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(V1_SCHEMA).unwrap();
        conn.execute_batch("CREATE TABLE payments (id INTEGER PRIMARY KEY, algo TEXT);").unwrap();
    }
    let err = Pos::open(&path, None).err().expect("debía fallar");
    assert!(err.to_string().contains("no se pudo migrar"), "{err}");
    // La transacción se revirtió: sigue sin la columna nueva
    let conn = rusqlite::Connection::open(&path).unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_table_info('sales') WHERE name='user_id'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0, "no debe quedar migrada a medias");
}

#[test]
fn un_importe_fuera_de_rango_no_se_convierte_en_i64_max() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("pos.db");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(V1_SCHEMA).unwrap();
        // 1e12 pesos = 1e14 centavos, muy por encima de MAX_MONEY. SQLite CAST saturaría
        // a i64::MAX y las sumas «antes/después» seguirían cuadrando.
        conn.execute("INSERT INTO products (name, price, cost) VALUES ('Carísimo', 1e12, 0)", [])
            .unwrap();
    }

    let err = Pos::open(&path, None).err().expect("debía rechazar el importe");
    assert!(err.to_string().contains("fuera de rango"), "{err}");

    // Nada se modificó: sigue en v0 y el precio original sigue ahí.
    let conn = rusqlite::Connection::open(&path).unwrap();
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(version, 0);
    let price: f64 = conn.query_row("SELECT price FROM products", [], |r| r.get(0)).unwrap();
    assert_eq!(price, 1e12);
}
