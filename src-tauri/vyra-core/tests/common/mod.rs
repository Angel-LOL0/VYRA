#![allow(dead_code)]

use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tempfile::TempDir;
use vyra_core::*;

pub const ADMIN_USER: &str = "admin";
pub const ADMIN_PW: &str = "admin-1234";
pub const CASHIER_USER: &str = "ana";
pub const CASHIER_PW: &str = "cajero-1234";

pub struct Env {
    pub dir: TempDir,
    pub pos: Pos,
}

impl Env {
    pub fn db_path(&self) -> PathBuf {
        self.dir.path().join("pos.db")
    }
    pub fn backup_dir(&self) -> PathBuf {
        self.dir.path().join("backups")
    }
    /// Conexión independiente a la misma base (para contar filas o manipular datos a propósito).
    pub fn raw(&self) -> Connection {
        Connection::open(self.db_path()).unwrap()
    }
    pub fn count(&self, table: &str) -> i64 {
        self.raw()
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }
}

pub fn open_in(dir: &Path) -> Pos {
    Pos::open(&dir.join("pos.db"), Some(dir.join("backups"))).unwrap()
}

/// Instalación nueva: un administrador y un cajero. Queda con la sesión del administrador abierta.
pub fn install() -> Env {
    let dir = TempDir::new().unwrap();
    let pos = open_in(dir.path());
    pos.setup_first_admin(ADMIN_USER, "Administrador", ADMIN_PW)
        .unwrap();
    pos.save_user(UserInput {
        id: None,
        username: CASHIER_USER.into(),
        display_name: "Ana (cajera)".into(),
        role: Role::Cashier,
        password: Some(CASHIER_PW.into()),
        active: true,
    })
    .unwrap();
    Env { dir, pos }
}

pub fn admin(pos: &Pos) -> User {
    pos.login(ADMIN_USER, ADMIN_PW).unwrap()
}

pub fn cashier(pos: &Pos) -> User {
    pos.login(CASHIER_USER, CASHIER_PW).unwrap()
}

static COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn token() -> String {
    format!("op-{}", COUNTER.fetch_add(1, Ordering::SeqCst))
}

/// Pesos (literal de prueba, p. ej. 116.0) → centavos. Solo se usa en las pruebas.
pub fn c(pesos: f64) -> i64 {
    (pesos * 100.0).round() as i64
}

/// Crea un producto (requiere sesión de administrador). Precio con 16 % de impuesto incluido.
/// `price` y `cost` se dan en pesos (se guardan en centavos).
pub fn product(pos: &Pos, name: &str, price: f64, cost: f64, stock: f64) -> i64 {
    pos.save_product(ProductInput {
        id: None,
        sku: Some(name.to_uppercase().replace(' ', "-")),
        barcode: None,
        name: name.into(),
        category_id: None,
        price: c(price),
        cost: c(cost),
        stock,
        min_stock: 1.0,
        tax_rate: 16.0,
        track_stock: true,
        active: true,
        sale_unit: "pz".into(),
        wholesale_price: 0,
    })
    .unwrap()
}

pub fn find(pos: &Pos, id: i64) -> Product {
    pos.list_products(None, true)
        .unwrap()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap()
}

pub fn stock_of(pos: &Pos, id: i64) -> f64 {
    find(pos, id).stock
}

/// `paid` en pesos.
pub fn sale_input(pos: &Pos, items: &[(i64, f64)], method: &str, paid: f64) -> SaleInput {
    SaleInput {
        client_token: token(),
        customer_id: None,
        items: items
            .iter()
            .map(|(id, q)| SaleItemInput {
                product_id: *id,
                quantity: *q,
                unit_price: find(pos, *id).price,
                discount: 0,
            })
            .collect(),
        discount: 0,
        payment_method: method.into(),
        amount_paid: c(paid),
        note: None,
    }
}

pub fn sell(pos: &Pos, items: &[(i64, f64)], method: &str, paid: f64) -> SaleDetail {
    pos.create_sale(sale_input(pos, items, method, paid))
        .unwrap()
}

/// Igual que `sell`, con lo recibido ya en centavos.
pub fn sell_cents(pos: &Pos, items: &[(i64, f64)], method: &str, paid_cents: i64) -> SaleDetail {
    let mut input = sale_input(pos, items, method, 0.0);
    input.amount_paid = paid_cents;
    pos.create_sale(input).unwrap()
}

/// Compara un importe en centavos con un valor en pesos escrito en la prueba (exacto).
pub fn approx(cents: i64, pesos: f64) {
    assert_eq!(cents, c(pesos), "{} ≠ {pesos}", money::fmt(cents));
}

pub fn assert_consistent(pos: &Pos) {
    let report = pos.verify_integrity().unwrap();
    assert!(
        report.ok,
        "la verificación encontró inconsistencias: {:#?}",
        report.issues
    );
}

#[macro_export]
macro_rules! denied {
    ($e:expr, $what:expr) => {
        match $e {
            Err(Error::Forbidden(_)) => {}
            other => panic!(
                "«{}»: se esperaba Forbidden, salió {:?}",
                $what,
                other.map(|_| "Ok")
            ),
        }
    };
}
