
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
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    sku         TEXT UNIQUE,
    barcode     TEXT UNIQUE,
    name        TEXT NOT NULL,
    category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
    price       REAL NOT NULL DEFAULT 0,
    cost        REAL NOT NULL DEFAULT 0,
    stock       REAL NOT NULL DEFAULT 0,
    min_stock   REAL NOT NULL DEFAULT 0,
    tax_rate    REAL NOT NULL DEFAULT 16,
    track_stock INTEGER NOT NULL DEFAULT 1,
    active      INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT NOT NULL DEFAULT (datetime('now','localtime'))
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
    opening_amount  REAL NOT NULL DEFAULT 0,
    closing_amount  REAL,
    expected_amount REAL,
    difference      REAL,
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
    amount     REAL NOT NULL CHECK (amount > 0),
    reason     TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS sales (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    folio           TEXT NOT NULL DEFAULT '',
    client_token    TEXT UNIQUE,
    customer_id     INTEGER REFERENCES customers(id) ON DELETE SET NULL,
    user_id         INTEGER REFERENCES users(id),
    subtotal        REAL NOT NULL DEFAULT 0,
    discount        REAL NOT NULL DEFAULT 0,
    tax             REAL NOT NULL DEFAULT 0,
    total           REAL NOT NULL DEFAULT 0,
    payment_method  TEXT NOT NULL,
    amount_paid     REAL NOT NULL DEFAULT 0,
    change_amount   REAL NOT NULL DEFAULT 0,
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
    unit_price REAL NOT NULL,
    unit_cost  REAL NOT NULL DEFAULT 0,
    discount   REAL NOT NULL DEFAULT 0,
    tax_rate   REAL NOT NULL DEFAULT 0,
    total      REAL NOT NULL,
    tracked    INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS payments (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    sale_id       INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
    method        TEXT NOT NULL CHECK (method IN ('cash','card','transfer')),
    amount        REAL NOT NULL,
    tendered      REAL NOT NULL,
    change_amount REAL NOT NULL DEFAULT 0,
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
    ('cashier_max_discount_pct', '10');
