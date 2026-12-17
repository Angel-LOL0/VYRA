use crate::money::{fmt, MAX_MONEY};
use crate::{Error, Result, SCHEMA_VERSION};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

pub(crate) const SETTING_KEYS: [&str; 8] = [
    "business_name",
    "business_address",
    "business_phone",
    "currency",
    "default_tax",
    "ticket_footer",
    "cashier_max_discount_pct",
    "printer_name",
];

pub(crate) const REQUIRED_TABLES: [&str; 13] = [
    "users",
    "categories",
    "products",
    "customers",
    "cash_sessions",
    "cash_movements",
    "sales",
    "sale_items",
    "payments",
    "stock_movements",
    "print_jobs",
    "audit_log",
    "settings",
];

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    username      TEXT NOT NULL UNIQUE COLLATE NOCASE,
    display_name  TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    role          TEXT NOT NULL CHECK (role IN ('admin','cashier')),
    active        INTEGER NOT NULL DEFAULT 1,
    created_at    TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS categories (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS products (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    sku             TEXT UNIQUE,
    barcode         TEXT UNIQUE,
    name            TEXT NOT NULL,
    category_id     INTEGER REFERENCES categories(id) ON DELETE SET NULL,
    price           INTEGER NOT NULL DEFAULT 0,
    cost            INTEGER NOT NULL DEFAULT 0,
    stock           REAL NOT NULL DEFAULT 0,
    min_stock       REAL NOT NULL DEFAULT 0,
    tax_rate        REAL NOT NULL DEFAULT 16,
    track_stock     INTEGER NOT NULL DEFAULT 1,
    active          INTEGER NOT NULL DEFAULT 1,
    sale_unit       TEXT NOT NULL DEFAULT 'pz' CHECK (sale_unit IN ('pz','kg','g','l','ml')),
    wholesale_price INTEGER NOT NULL DEFAULT 0,
    created_at      TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS customers (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL,
    phone      TEXT,
    email      TEXT,
    address    TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS cash_sessions (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    opened_at       TEXT NOT NULL DEFAULT (datetime('now','localtime')),
    closed_at       TEXT,
    opened_by       INTEGER REFERENCES users(id),
    closed_by       INTEGER REFERENCES users(id),
    opening_amount  INTEGER NOT NULL DEFAULT 0,
    closing_amount  INTEGER,
    expected_amount INTEGER,
    difference      INTEGER,
    status          TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','closed')),
    note            TEXT
);
-- Solo puede haber una caja abierta a la vez.
CREATE UNIQUE INDEX IF NOT EXISTS idx_one_open_session ON cash_sessions(status) WHERE status = 'open';

CREATE TABLE IF NOT EXISTS cash_movements (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id INTEGER NOT NULL REFERENCES cash_sessions(id),
    user_id    INTEGER REFERENCES users(id),
    kind       TEXT NOT NULL CHECK (kind IN ('in','out')),
    amount     INTEGER NOT NULL CHECK (amount > 0),
    reason     TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS sales (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    folio           TEXT NOT NULL DEFAULT '',
    client_token    TEXT UNIQUE,
    customer_id     INTEGER REFERENCES customers(id) ON DELETE SET NULL,
    user_id         INTEGER REFERENCES users(id),
    subtotal        INTEGER NOT NULL DEFAULT 0,
    discount        INTEGER NOT NULL DEFAULT 0,
    tax             INTEGER NOT NULL DEFAULT 0,
    total           INTEGER NOT NULL DEFAULT 0,
    payment_method  TEXT NOT NULL,
    amount_paid     INTEGER NOT NULL DEFAULT 0,
    change_amount   INTEGER NOT NULL DEFAULT 0,
    status          TEXT NOT NULL DEFAULT 'completed' CHECK (status IN ('completed','cancelled')),
    cash_session_id INTEGER REFERENCES cash_sessions(id),
    note            TEXT,
    created_at      TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS sale_items (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    sale_id    INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
    product_id INTEGER REFERENCES products(id) ON DELETE SET NULL,
    name       TEXT NOT NULL,
    quantity   REAL NOT NULL,
    unit_price INTEGER NOT NULL,
    unit_cost  INTEGER NOT NULL DEFAULT 0,
    discount   INTEGER NOT NULL DEFAULT 0,
    tax_rate   REAL NOT NULL DEFAULT 0,
    total      INTEGER NOT NULL,
    tracked    INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS payments (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    sale_id       INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
    method        TEXT NOT NULL CHECK (method IN ('cash','card','transfer')),
    amount        INTEGER NOT NULL,
    tendered      INTEGER NOT NULL,
    change_amount INTEGER NOT NULL DEFAULT 0,
    created_at    TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS stock_movements (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    product_id INTEGER NOT NULL REFERENCES products(id),
    user_id    INTEGER REFERENCES users(id),
    sale_id    INTEGER REFERENCES sales(id),
    kind       TEXT NOT NULL,
    quantity   REAL NOT NULL,
    note       TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

-- Intentos de impresión: se registran aparte y nunca modifican la venta.
CREATE TABLE IF NOT EXISTS print_jobs (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    sale_id    INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
    user_id    INTEGER REFERENCES users(id),
    status     TEXT NOT NULL CHECK (status IN ('ok','error')),
    error      TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS audit_log (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id    INTEGER,
    username   TEXT,
    action     TEXT NOT NULL,
    detail     TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

-- Historial de migraciones del esquema (la versión vigente también está en PRAGMA user_version).
CREATE TABLE IF NOT EXISTS schema_migrations (
    version    INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    applied_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
    notes      TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sales_created  ON sales(created_at);
CREATE INDEX IF NOT EXISTS idx_sales_session  ON sales(cash_session_id);
CREATE INDEX IF NOT EXISTS idx_sales_user     ON sales(user_id);
CREATE INDEX IF NOT EXISTS idx_items_sale     ON sale_items(sale_id);
CREATE INDEX IF NOT EXISTS idx_payments_sale  ON payments(sale_id);
CREATE INDEX IF NOT EXISTS idx_stockmov_prod  ON stock_movements(product_id);
CREATE INDEX IF NOT EXISTS idx_stockmov_sale  ON stock_movements(sale_id);
CREATE INDEX IF NOT EXISTS idx_products_name  ON products(name);

INSERT OR IGNORE INTO settings (key, value) VALUES
    ('business_name', 'Mi Negocio'),
    ('business_address', ''),
    ('business_phone', ''),
    ('currency', 'MXN'),
    ('default_tax', '0'),
    ('ticket_footer', '¡Gracias por su compra!'),
    ('cashier_max_discount_pct', '10'),
    ('printer_name', '');
"#;

pub(crate) fn apply_pragmas(conn: &Connection) -> Result<()> {
    // synchronous=FULL: una venta confirmada sobrevive a un corte de luz.
    conn.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;",
    )?;
    Ok(())
}

pub(crate) fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    apply_pragmas(&conn)?;
    migrate(&conn, Some(path))?;
    Ok(conn)
}

fn has_table(conn: &Connection, table: &str) -> Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name = ?1",
        [table],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
        [table, column],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// Base creada por la versión anterior de la app: existe `sales` pero sin `user_id`.
fn is_legacy(conn: &Connection) -> Result<bool> {
    Ok(has_table(conn, "sales")? && !has_column(conn, "sales", "user_id")?)
}

/// Columnas que la versión anterior no tenía (`CREATE TABLE IF NOT EXISTS` no las agrega).
/// Columnas que versiones anteriores no ten?an (`CREATE TABLE IF NOT EXISTS` no las agrega).
const ADDED_COLUMNS: [(&str, &str, &str); 11] = [
    ("cash_sessions", "opened_by", "INTEGER"),
    ("cash_sessions", "closed_by", "INTEGER"),
    ("cash_sessions", "difference", "REAL"),
    ("cash_movements", "user_id", "INTEGER"),
    ("sales", "client_token", "TEXT"),
    ("sales", "user_id", "INTEGER"),
    ("sale_items", "tracked", "INTEGER NOT NULL DEFAULT 1"),
    ("stock_movements", "user_id", "INTEGER"),
    ("stock_movements", "sale_id", "INTEGER"),
    ("products", "sale_unit", "TEXT NOT NULL DEFAULT 'pz'"),
    ("products", "wholesale_price", "INTEGER NOT NULL DEFAULT 0"),
];

/// Columnas imprescindibles: si faltan después de migrar, se avisa con un mensaje claro.
const REQUIRED_COLUMNS: [(&str, &str); 12] = [
    ("sales", "user_id"),
    ("sales", "client_token"),
    ("sale_items", "tracked"),
    ("stock_movements", "sale_id"),
    ("stock_movements", "user_id"),
    ("cash_sessions", "opened_by"),
    ("cash_sessions", "difference"),
    ("cash_movements", "user_id"),
    ("payments", "tendered"),
    ("users", "password_hash"),
    ("products", "sale_unit"),
    ("products", "wholesale_price"),
];

// ---------------------------------------------------------------------------------------------
// Migraciones versionadas
//
//   v0  base de la primera versión de la app (sin `user_version`) o inexistente
//   v1  usuarios, pagos, bitácora, idempotencia…  (importes en REAL / pesos)
//   v2  importes en centavos enteros (INTEGER)
//   v0  base de la primera versi?n de la app (sin `user_version`) o inexistente
//   v1  usuarios, pagos, bit?cora e idempotencia?  (importes en REAL / pesos)
//   v2  importes en centavos enteros (INTEGER)
//   v3  unidad de venta (pz/kg/g) y precio mayoreo
//   v4  unidades ampliadas (litro/ml)                   <- SCHEMA_VERSION actual
//
// Reglas: se ejecutan solo las pendientes, TODAS dentro de una ?nica transacci?n junto con la
// nueva versi?n (o se aplica todo o no se toca nada) y, antes, se guarda una copia verificada.
// ---------------------------------------------------------------------------------------------

struct Migration {
    to: i64,
    name: &'static str,
    apply: fn(&Connection, &mut Vec<String>) -> Result<()>,
}

const MIGRATIONS: [Migration; 4] = [
    Migration {
        to: 1,
        name: "Usuarios, pagos, bit?cora e idempotencia",
        apply: m1_users_payments_audit,
    },
    Migration {
        to: 2,
        name: "Importes en centavos (INTEGER)",
        apply: m2_money_in_cents,
    },
    Migration {
        to: 3,
        name: "Unidad de venta y precio mayoreo",
        apply: m3_units_and_wholesale,
    },
    Migration {
        to: 4,
        name: "Unidades de venta ampliadas (litro/ml)",
        apply: m4_units_liters,
    },
];

pub(crate) fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

fn has_user_tables(conn: &Connection) -> Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
        [],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

fn record_migration(conn: &Connection, version: i64, name: &str, notes: &str) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO schema_migrations (version, name, notes) VALUES (?1, ?2, ?3)",
        rusqlite::params![version, name, notes],
    )?;
    Ok(())
}

fn fk_violations(conn: &Connection) -> Result<usize> {
    let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
    let n = stmt.query_map([], |_| Ok(()))?.count();
    Ok(n)
}

/// Lleva la base de datos a `SCHEMA_VERSION`. Con `db_path` guarda antes una copia verificable
/// (`pos.db.premigracion-vN`). Es seguro llamarla en cada arranque: si no hay nada pendiente, no hace nada.
pub(crate) fn migrate(conn: &Connection, db_path: Option<&Path>) -> Result<()> {
    let from = schema_version(conn)?;
    if from > SCHEMA_VERSION {
        return Err(Error::Msg(
            "La base de datos pertenece a una versión más nueva de la aplicación".into(),
        ));
    }
    // Instalación nueva: se crea directamente el esquema vigente.
    if !has_user_tables(conn)? {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(SCHEMA)?;
        record_migration(
            &tx,
            SCHEMA_VERSION,
            "Esquema inicial (importes en centavos)",
            "instalación nueva",
        )?;
        tx.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
        tx.commit()?;
        return Ok(());
    }
    if from == SCHEMA_VERSION {
        return check_required(conn, false);
    }

    let backup = match db_path {
        Some(p) => Some(snapshot_before_migration(conn, p, from)?),
        None => None,
    };

    // Reconstruir tablas exige llaves foráneas apagadas y `legacy_alter_table` (ambos se fijan
    // fuera de la transacción y se restauran siempre).
    conn.execute_batch("PRAGMA foreign_keys = OFF; PRAGMA legacy_alter_table = ON;")?;
    let result = (|| -> Result<()> {
        let tx = conn.unchecked_transaction()?;
        let fk_before = fk_violations(&tx)?;
        let mut notes: Vec<String> = Vec::new();
        for m in MIGRATIONS.iter().filter(|m| m.to > from) {
            let mut mine = Vec::new();
            (m.apply)(&tx, &mut mine)?;
            record_migration(&tx, m.to, m.name, &mine.join("; "))?;
            notes.extend(mine);
        }
        for m in MIGRATIONS.iter().filter(|m| m.to <= from) {
            tx.execute(
                "INSERT OR IGNORE INTO schema_migrations (version, name, notes) VALUES (?1, ?2, 'aplicada antes de existir este historial')",
                rusqlite::params![m.to, m.name],
            )?;
        }
        check_required(&tx, false)?;
        if fk_violations(&tx)? > fk_before {
            return Err(Error::Msg("la migración dejó referencias rotas".into()));
        }
        let detail = format!(
            "versión {from} → {SCHEMA_VERSION}{}",
            if notes.is_empty() {
                String::new()
            } else {
                format!(": {}", notes.join("; "))
            }
        );
        tx.execute(
            "INSERT INTO audit_log (action, detail) VALUES ('db.migrate', ?1)",
            [detail],
        )?;
        tx.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
        tx.commit()?;
        Ok(())
    })();
    // Se restauran siempre, pero si la migración falló se conserva su error original.
    // Si terminó bien, un fallo aquí NO se puede ignorar: dejaría FK apagadas en la conexión.
    let restore = conn.execute_batch("PRAGMA legacy_alter_table = OFF; PRAGMA foreign_keys = ON;");
    if result.is_ok() {
        restore.map_err(|e| {
            Error::Msg(format!(
                "La migración terminó pero no se pudieron restaurar las PRAGMAs: {e}"
            ))
        })?;
    }
    result.map_err(|e| {
        let text = e.to_string();
        if text.contains("no se pudo migrar") {
            return e;
        }
        let copia = backup.map(|b| format!(" Tu copia previa está en {}.", b.display())).unwrap_or_default();
        Error::Msg(format!(
            "La base de datos no se pudo migrar de la versión {from} a la {SCHEMA_VERSION} ({text}). No se modificó nada.{copia}"
        ))
    })
}

/// Copia consistente (VACUUM INTO) de la base ANTES de migrar, comprobada: íntegra y con el
/// mismo número de filas en cada tabla.
fn snapshot_before_migration(conn: &Connection, path: &Path, from: i64) -> Result<PathBuf> {
    let copy = path.with_extension(format!("db.premigracion-v{from}"));
    let fail = |e: &dyn std::fmt::Display| {
        Error::Msg(format!(
            "No se pudo guardar la copia previa a la migración ({}): {e}",
            copy.display()
        ))
    };
    if copy.exists() {
        std::fs::remove_file(&copy).map_err(|e| fail(&e))?;
    }
    let copy_str = copy
        .to_str()
        .ok_or_else(|| fail(&"ruta no válida"))?
        .to_string();
    conn.execute("VACUUM INTO ?1", [&copy_str])
        .map_err(|e| fail(&e))?;

    let check = Connection::open_with_flags(&copy, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| fail(&e))?;
    let ic: String = check
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| fail(&e))?;
    if ic != "ok" {
        return Err(fail(&format!("la copia no es íntegra: {ic}")));
    }
    let tables: Vec<String> = {
        let mut stmt = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            )
            .map_err(|e| fail(&e))?;
        let rows = stmt
            .query_map([], |r| r.get(0))
            .map_err(|e| fail(&e))?
            .collect::<rusqlite::Result<Vec<String>>>()
            .map_err(|e| fail(&e))?;
        rows
    };
    for t in tables {
        let q = format!("SELECT COUNT(*) FROM \"{t}\"");
        let a: i64 = conn.query_row(&q, [], |r| r.get(0)).map_err(|e| fail(&e))?;
        let b: i64 = check
            .query_row(&q, [], |r| r.get(0))
            .map_err(|e| fail(&e))?;
        if a != b {
            return Err(fail(&format!("la tabla {t} no coincide ({a} ≠ {b} filas)")));
        }
    }
    Ok(copy)
}

/// v0 → v1: columnas nuevas, tablas nuevas y reconstrucción de lo que la primera versión no guardaba.
fn m1_users_payments_audit(tx: &Connection, notes: &mut Vec<String>) -> Result<()> {
    let legacy = is_legacy(tx)?;

    // 1) Agregar columnas nuevas a tablas que ya existían
    for (table, column, ddl) in ADDED_COLUMNS {
        if has_table(tx, table)? && !has_column(tx, table, column)? {
            tx.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {ddl};"))?;
        }
    }
    // La versión anterior no impedía varias cajas abiertas; el índice único de ahora sí.
    if legacy && has_table(tx, "cash_sessions")? {
        let auto_closed =
            "status = 'open' AND id <> (SELECT MAX(id) FROM cash_sessions WHERE status = 'open')";
        let marked = "note LIKE '%[cerrada automáticamente al migrar]%'";
        // Hay una sola caja abierta permitida, así que el resto se cierra. Se calcula el
        // esperado con las mismas reglas del verificador para que `verify_integrity` no
        // reporte cajas cerradas sin arqueo justo después de migrar.
        let recomputed = "opening_amount \
             + COALESCE((SELECT SUM(total) FROM sales WHERE cash_session_id = cash_sessions.id \
                         AND status='completed' AND payment_method='cash'), 0) \
             + COALESCE((SELECT SUM(amount) FROM cash_movements WHERE session_id = cash_sessions.id AND kind='in'), 0) \
             - COALESCE((SELECT SUM(amount) FROM cash_movements WHERE session_id = cash_sessions.id AND kind='out'), 0)";
        tx.execute_batch(&format!(
            "UPDATE cash_sessions SET status = 'closed', \
             closed_at = COALESCE(closed_at, datetime('now','localtime')), \
             expected_amount = COALESCE(expected_amount, {recomputed}), \
             note = COALESCE(note || ' ', '') || '[cerrada automáticamente al migrar]' \
             WHERE {auto_closed}; \
             UPDATE cash_sessions SET \
             closing_amount = COALESCE(closing_amount, expected_amount), \
             difference = COALESCE(difference, 0) \
             WHERE {marked};"
        ))?;
        let n: i64 = tx.query_row(
            &format!("SELECT COUNT(*) FROM cash_sessions WHERE {marked}"),
            [],
            |r| r.get(0),
        )?;
        if n > 0 {
            notes.push(format!(
                "{n} caja(s) abiertas de más se cerraron con su arqueo"
            ));
        }
    }

    // Si una tabla existente tiene una forma que no sabemos migrar, avisar ANTES de crear índices
    // (si no, el error sería un «no such column» críptico).
    check_required(tx, true)?;

    // 2) Tablas e índices que falten
    tx.execute_batch(SCHEMA)?;

    // 3) Reconstruir los datos nuevos a partir de los antiguos (importes aún en pesos: v2 los convierte)
    if legacy {
        tx.execute_batch(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_sales_token ON sales(client_token);
             -- cada venta antigua tenía el pago dentro de la propia venta
             INSERT INTO payments (sale_id, method, amount, tendered, change_amount, created_at)
                 SELECT id, payment_method, total, amount_paid, change_amount, created_at FROM sales
                 WHERE id NOT IN (SELECT sale_id FROM payments);
             -- partidas de servicios (sin inventario) no deben contarse como descontadas
             UPDATE sale_items SET tracked = COALESCE((SELECT p.track_stock FROM products p WHERE p.id = sale_items.product_id), 1);
             -- ligar los movimientos de inventario antiguos con su venta (por el folio de la nota)
             UPDATE stock_movements SET sale_id = (SELECT s.id FROM sales s WHERE s.folio = substr(stock_movements.note, 7))
                 WHERE sale_id IS NULL AND kind = 'sale' AND note LIKE 'Venta V-%';
             UPDATE stock_movements SET sale_id = (SELECT s.id FROM sales s WHERE s.folio = substr(stock_movements.note, 19))
                 WHERE sale_id IS NULL AND kind = 'return' AND note LIKE 'Cancelación venta V-%';
             UPDATE cash_sessions SET difference = round(closing_amount - expected_amount, 2)
                 WHERE status = 'closed' AND difference IS NULL AND closing_amount IS NOT NULL AND expected_amount IS NOT NULL;",
        )?;
        notes.push("base de la primera versión actualizada".into());
    }
    Ok(())
}

/// (tabla, todas las columnas, columnas de dinero)
const MONEY_TABLES: [(&str, &str, &str); 6] = [
    ("products", "id,sku,barcode,name,category_id,price,cost,stock,min_stock,tax_rate,track_stock,active,created_at", "price,cost"),
    (
        "cash_sessions",
        "id,opened_at,closed_at,opened_by,closed_by,opening_amount,closing_amount,expected_amount,difference,status,note",
        "opening_amount,closing_amount,expected_amount,difference",
    ),
    ("cash_movements", "id,session_id,user_id,kind,amount,reason,created_at", "amount"),
    (
        "sales",
        "id,folio,client_token,customer_id,user_id,subtotal,discount,tax,total,payment_method,amount_paid,change_amount,status,cash_session_id,note,created_at",
        "subtotal,discount,tax,total,amount_paid,change_amount",
    ),
    (
        "sale_items",
        "id,sale_id,product_id,name,quantity,unit_price,unit_cost,discount,tax_rate,total,tracked",
        "unit_price,unit_cost,discount,total",
    ),
    ("payments", "id,sale_id,method,amount,tendered,change_amount,created_at", "amount,tendered,change_amount"),
];

/// Regla de conversión: centavos = ROUND(pesos × 100), mitad hacia afuera de cero. Los valores
/// antiguos ya estaban redondeados a centavos, así que normalmente es exacto; cualquier valor con
/// fracción de centavo se redondea y se cuenta en la bitácora. NULL sigue siendo NULL.
fn cents(col: &str) -> String {
    format!("CAST(ROUND({col} * 100) AS INTEGER)")
}

/// v1 → v2: reconstruye las tablas con importes INTEGER y copia los datos convertidos,
/// comprobando filas y sumas antes y después.

fn m3_units_and_wholesale(tx: &Connection, notes: &mut Vec<String>) -> Result<()> {
    // Asegura columnas (DBs v2 no pasaron por el alta de ADDED_COLUMNS de m1).
    if has_table(tx, "products")? && !has_column(tx, "products", "sale_unit")? {
        tx.execute_batch("ALTER TABLE products ADD COLUMN sale_unit TEXT NOT NULL DEFAULT 'pz';")?;
    }
    if has_table(tx, "products")? && !has_column(tx, "products", "wholesale_price")? {
        tx.execute_batch("ALTER TABLE products ADD COLUMN wholesale_price INTEGER NOT NULL DEFAULT 0;")?;
    }
    if has_column(tx, "products", "sale_unit")? {
        tx.execute_batch(
            "UPDATE products SET sale_unit = 'pz'
             WHERE sale_unit IS NULL OR TRIM(sale_unit) = ''
                OR sale_unit NOT IN ('pz','kg','g');",
        )?;
    }
    if has_column(tx, "products", "wholesale_price")? {
        tx.execute_batch("UPDATE products SET wholesale_price = 0 WHERE wholesale_price IS NULL OR wholesale_price < 0;")?;
    }
    notes.push("Se agreg? unidad de venta (pz/kg/g) y precio mayoreo a productos (compatibles con datos existentes).".into());
    Ok(())
}

/// v3 -> v4: permite litros y mililitros como unidad de venta.
/// Reconstruye la tabla products para ampliar el CHECK de sale_unit preservando datos.
fn m4_units_liters(tx: &Connection, notes: &mut Vec<String>) -> Result<()> {
    // Asegura columnas aunque v3 no las haya agregado (compatibilidad defensiva).
    if has_table(tx, "products")? && !has_column(tx, "products", "sale_unit")? {
        tx.execute_batch("ALTER TABLE products ADD COLUMN sale_unit TEXT NOT NULL DEFAULT 'pz';")?;
    }
    if has_table(tx, "products")? && !has_column(tx, "products", "wholesale_price")? {
        tx.execute_batch("ALTER TABLE products ADD COLUMN wholesale_price INTEGER NOT NULL DEFAULT 0;")?;
    }
    // Normalizar valores inesperados antes de reconstruir.
    tx.execute_batch(
        "UPDATE products SET sale_unit = 'pz'
         WHERE sale_unit IS NULL OR TRIM(sale_unit) = ''
            OR sale_unit NOT IN ('pz','kg','g','l','ml');
         UPDATE products SET wholesale_price = 0 WHERE wholesale_price IS NULL OR wholesale_price < 0;",
    )?;
    tx.execute_batch(
        "ALTER TABLE products RENAME TO products__v3;
        CREATE TABLE products (
            id              INTEGER PRIMARY KEY AUTOINCREMENT,
            sku             TEXT UNIQUE,
            barcode         TEXT UNIQUE,
            name            TEXT NOT NULL,
            category_id     INTEGER REFERENCES categories(id) ON DELETE SET NULL,
            price           INTEGER NOT NULL DEFAULT 0,
            cost            INTEGER NOT NULL DEFAULT 0,
            stock           REAL NOT NULL DEFAULT 0,
            min_stock       REAL NOT NULL DEFAULT 0,
            tax_rate        REAL NOT NULL DEFAULT 16,
            track_stock     INTEGER NOT NULL DEFAULT 1,
            active          INTEGER NOT NULL DEFAULT 1,
            sale_unit       TEXT NOT NULL DEFAULT 'pz' CHECK (sale_unit IN ('pz','kg','g','l','ml')),
            wholesale_price INTEGER NOT NULL DEFAULT 0,
            created_at      TEXT NOT NULL DEFAULT (datetime('now','localtime'))
        );
        INSERT INTO products (id,sku,barcode,name,category_id,price,cost,stock,min_stock,tax_rate,track_stock,active,sale_unit,wholesale_price,created_at)
        SELECT id,sku,barcode,name,category_id,price,cost,stock,min_stock,tax_rate,track_stock,active,
               CASE WHEN sale_unit IN ('pz','kg','g','l','ml') THEN sale_unit ELSE 'pz' END,
               COALESCE(wholesale_price,0), created_at
        FROM products__v3;
        DROP TABLE products__v3;
        CREATE INDEX IF NOT EXISTS idx_products_name ON products(name);
        DELETE FROM sqlite_sequence WHERE name = 'products';
        INSERT INTO sqlite_sequence (name, seq) SELECT 'products', COALESCE(MAX(id),0) FROM products;",
    )?;
    notes.push("Se habilitaron unidades litro (l) y mililitro (ml) para productos.".into());
    Ok(())
}
fn m2_money_in_cents(tx: &Connection, notes: &mut Vec<String>) -> Result<()> {
    // «Antes»: filas, suma en centavos y cuántos valores tenían fracción de centavo.
    let mut before: Vec<(String, i64, Vec<(String, i64, i64)>)> = Vec::new();
    for (table, _, money) in MONEY_TABLES {
        let rows: i64 = tx.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        let mut cols = Vec::new();
        for col in money.split(',') {
            // `CAST` de SQLite satura a i64::MAX fuera de rango y las sumas «antes/después»
            // seguirían cuadrando: se rechaza antes de tocar nada. `difference` sí puede ser
            // negativa (contado menor que el esperado).
            let min = if col == "difference" {
                -(MAX_MONEY as f64)
            } else {
                0.0
            };
            let bad: i64 = tx.query_row(
                &format!(
                    "SELECT COUNT(*) FROM {table} \
                     WHERE {col} IS NOT NULL AND ({col}*100 < ?1 OR {col}*100 > ?2)"
                ),
                rusqlite::params![min, MAX_MONEY as f64],
                |r| r.get(0),
            )?;
            if bad > 0 {
                return Err(Error::Msg(format!(
                    "{table}.{col}: importe fuera de rango (0 a {}; difference admite negativos)",
                    fmt(MAX_MONEY)
                )));
            }
            let (sum, frac): (i64, i64) = tx.query_row(
                &format!(
                    "SELECT COALESCE(SUM({}),0), COALESCE(SUM(ABS({col}*100 - ROUND({col}*100)) > 0.001),0) FROM {table}",
                    cents(col)
                ),
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            cols.push((col.to_string(), sum, frac));
        }
        before.push((table.to_string(), rows, cols));
    }

    // Apartar las tablas viejas (y sus índices) y crear las nuevas con el esquema vigente.
    for (table, _, _) in MONEY_TABLES {
        let idx: Vec<String> = {
            let mut stmt = tx.prepare("SELECT name FROM sqlite_master WHERE type='index' AND tbl_name = ?1 AND sql IS NOT NULL")?;
            let rows = stmt
                .query_map([table], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            rows
        };
        tx.execute_batch(&format!("ALTER TABLE {table} RENAME TO {table}__v1;"))?;
        for i in idx {
            tx.execute_batch(&format!("DROP INDEX IF EXISTS \"{i}\";"))?;
        }
    }
    tx.execute_batch(SCHEMA)?;

    let mut rounded = 0;
    for (table, cols, money) in MONEY_TABLES {
        let money_cols: Vec<&str> = money.split(',').collect();
        let select: Vec<String> = cols
            .split(',')
            .map(|c| {
                if money_cols.contains(&c) {
                    cents(c)
                } else {
                    c.to_string()
                }
            })
            .collect();
        tx.execute_batch(&format!(
            "INSERT INTO {table} ({cols}) SELECT {} FROM {table}__v1;
             DELETE FROM sqlite_sequence WHERE name = '{table}';
             INSERT INTO sqlite_sequence (name, seq) SELECT '{table}', seq FROM sqlite_sequence WHERE name = '{table}__v1';
             DROP TABLE {table}__v1;",
            select.join(",")
        ))?;

        // «Después»: mismas filas, mismas sumas, solo enteros.
        let (_, rows_before, cols_before) = before.iter().find(|b| b.0 == table).unwrap();
        let rows_after: i64 =
            tx.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        if rows_after != *rows_before {
            return Err(Error::Msg(format!(
                "{table}: {rows_before} filas antes, {rows_after} después"
            )));
        }
        for (col, sum_before, frac) in cols_before {
            let (sum_after, bad): (i64, i64) = tx.query_row(
                &format!(
                    "SELECT COALESCE(SUM({col}),0), COALESCE(SUM(typeof({col}) NOT IN ('integer','null')),0) FROM {table}"
                ),
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if sum_after != *sum_before || bad != 0 {
                return Err(Error::Msg(format!(
                    "{table}.{col}: la suma en centavos no coincide ({sum_before} ≠ {sum_after})"
                )));
            }
            rounded += frac;
        }
    }
    notes.push("importes convertidos a centavos enteros".into());
    if rounded > 0 {
        notes.push(format!(
            "{rounded} valor(es) con fracción de centavo se redondearon"
        ));
    }
    Ok(())
}

/// Verifica las columnas imprescindibles con un mensaje claro. `only_existing`: ignora las
/// tablas que todavía no existen (se crearán después).
fn check_required(conn: &Connection, only_existing: bool) -> Result<()> {
    for (table, column) in REQUIRED_COLUMNS {
        if only_existing && !has_table(conn, table)? {
            continue;
        }
        if !has_column(conn, table, column)? {
            return Err(Error::Msg(format!(
                "La base de datos existente tiene un formato que no se pudo migrar (falta {table}.{column}). \
                 No se modificó nada. Mueve o renombra pos.db para empezar de cero."
            )));
        }
    }
    Ok(())
}
