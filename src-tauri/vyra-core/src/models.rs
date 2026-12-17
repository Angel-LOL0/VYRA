use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ---------- Usuarios ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Cashier,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Cashier => "cashier",
        }
    }
    /// Cualquier valor desconocido se trata como el rol de menor privilegio.
    pub fn parse(s: &str) -> Role {
        if s == "admin" {
            Role::Admin
        } else {
            Role::Cashier
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInput {
    pub id: Option<i64>,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    /// Obligatoria al crear; opcional al editar (vacía = no cambiar).
    pub password: Option<String>,
    pub active: bool,
}

// ---------- Catálogo ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: i64,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub name: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub price: i64,
    pub cost: i64,
    pub stock: f64,
    pub min_stock: f64,
    pub tax_rate: f64,
    pub track_stock: bool,
    pub active: bool,
    /// "pz" | "kg" | "g" (unidad de venta/stock)
    pub sale_unit: String,
    /// Precio mayoreo en centavos; 0 = no aplica.
    pub wholesale_price: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductInput {
    pub id: Option<i64>,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub name: String,
    pub category_id: Option<i64>,
    pub price: i64,
    pub cost: i64,
    pub stock: f64,
    pub min_stock: f64,
    pub tax_rate: f64,
    pub track_stock: bool,
    pub active: bool,
    /// "pz" | "kg" | "g"
    #[serde(default = "default_sale_unit")]
    pub sale_unit: String,
    /// Precio mayoreo en centavos; 0 = no aplica.
    #[serde(default)]
    pub wholesale_price: i64,
}

fn default_sale_unit() -> String {
    "pz".into()
}

// ---------- Clientes ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Customer {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub total_spent: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerInput {
    pub id: Option<i64>,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
}

// ---------- Inventario ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockMovement {
    pub id: i64,
    pub product_id: i64,
    pub product_name: String,
    pub kind: String,
    pub quantity: f64,
    pub note: Option<String>,
    pub user_name: Option<String>,
    pub created_at: String,
}

// ---------- Ventas ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleItemInput {
    pub product_id: i64,
    pub quantity: f64,
    pub unit_price: i64,
    /// Descuento en monto aplicado a la línea (solo administradores).
    pub discount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleInput {
    /// Identificador único de la operación de cobro (idempotencia).
    /// Reenviar el mismo token nunca crea una segunda venta.
    pub client_token: String,
    pub customer_id: Option<i64>,
    pub items: Vec<SaleItemInput>,
    /// Descuento global en monto.
    pub discount: i64,
    /// "cash" | "card" | "transfer"
    pub payment_method: String,
    pub amount_paid: i64,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sale {
    pub id: i64,
    pub folio: String,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub user_id: Option<i64>,
    pub cashier: Option<String>,
    pub subtotal: i64,
    pub discount: i64,
    pub tax: i64,
    pub total: i64,
    pub payment_method: String,
    pub amount_paid: i64,
    pub change_amount: i64,
    pub status: String,
    pub created_at: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleItem {
    pub product_id: Option<i64>,
    pub name: String,
    pub quantity: f64,
    pub unit_price: i64,
    pub discount: i64,
    pub tax_rate: f64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentRow {
    pub method: String,
    pub amount: i64,
    pub tendered: i64,
    pub change_amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleDetail {
    #[serde(flatten)]
    pub sale: Sale,
    pub items: Vec<SaleItem>,
    pub payments: Vec<PaymentRow>,
    /// true si esta respuesta corresponde a una operación ya registrada (reintento).
    pub replayed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintJob {
    pub id: i64,
    pub sale_id: i64,
    pub status: String,
    pub error: Option<String>,
    pub created_at: String,
}

// ---------- Caja ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashSession {
    pub id: i64,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub opened_by: Option<i64>,
    pub opened_by_name: Option<String>,
    pub opening_amount: i64,
    pub closing_amount: Option<i64>,
    pub expected_amount: Option<i64>,
    pub difference: Option<i64>,
    pub status: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashMovement {
    pub id: i64,
    pub kind: String,
    pub amount: i64,
    pub reason: String,
    pub user_name: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashSummary {
    pub session: CashSession,
    pub cash_sales: i64,
    pub card_sales: i64,
    pub transfer_sales: i64,
    pub cash_in: i64,
    pub cash_out: i64,
    pub expected: i64,
    pub sales_count: i64,
    pub movements: Vec<CashMovement>,
}

// ---------- Reportes ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub today_total: i64,
    pub today_count: i64,
    pub month_total: i64,
    pub low_stock_count: i64,
    pub inventory_value: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    pub day: String,
    pub total: i64,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopProduct {
    pub name: String,
    pub quantity: f64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentTotal {
    pub method: String,
    pub total: i64,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportTotals {
    pub total: i64,
    pub count: i64,
    pub tax: i64,
    pub discount: i64,
    pub profit: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub totals: ReportTotals,
    pub by_day: Vec<DayTotal>,
    pub top_products: Vec<TopProduct>,
    pub by_payment: Vec<PaymentTotal>,
}

// ---------- Sistema ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub id: i64,
    pub username: Option<String>,
    pub action: String,
    pub detail: String,
    pub created_at: String,
    /// Texto legible para el usuario (se calcula al consultar; sirve también para registros antiguos).
    pub title: String,
    pub summary: String,
    /// "info" | "ok" | "warn" | "alert"
    pub level: String,
    /// "Sesión" | "Ventas" | "Caja" | "Inventario" | "Catálogo" | "Clientes" | "Sistema" | "Usuarios"
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub kind: String,
    pub reference: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReport {
    pub ok: bool,
    pub checked_products: i64,
    pub checked_sales: i64,
    pub checked_sessions: i64,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    pub name: String,
    pub path: String,
    pub size: u64,
}

// ---------- Perfil (catálogo + configuración portable) ----------

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileProduct {
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub name: String,
    pub category: Option<String>,
    pub price: i64,
    #[serde(default)]
    pub cost: i64,
    /// Solo se usa al CREAR el producto; nunca pisa existencias de uno existente.
    #[serde(default)]
    pub stock: f64,
    #[serde(default)]
    pub min_stock: f64,
    #[serde(default)]
    pub tax_rate: f64,
    #[serde(default = "yes")]
    pub track_stock: bool,
    #[serde(default = "default_sale_unit")]
    pub sale_unit: String,
    #[serde(default)]
    pub wholesale_price: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCustomer {
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub version: u32,
    #[serde(default)]
    pub settings: HashMap<String, String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub products: Vec<ProfileProduct>,
    #[serde(default)]
    pub customers: Vec<ProfileCustomer>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub settings_updated: u32,
    pub categories_added: u32,
    pub products_added: u32,
    pub products_updated: u32,
    pub customers_added: u32,
}

// ---------- Importación de inventario desde CSV / Excel ----------

/// Una fila del archivo que no se puede importar, con el número de fila tal como se
/// ve en Excel/Calc (la primera fila de datos es la 2 si la 1 son los encabezados).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRowError {
    pub row: u32,
    pub message: String,
}

/// Resumen de una fila válida para mostrar en la vista previa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPreviewRow {
    pub row: u32,
    pub name: String,
    /// `create` (no existe todavía) o `update` (se fusionará con uno existente).
    pub action: String,
    pub price: i64,
}

/// Resultado de leer el archivo SIN escribir nada: sirve para que el administrador
/// revise qué se va a crear/actualizar y corrija los errores antes de importar.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogImportPreview {
    /// `csv` o `excel`.
    pub format: String,
    /// Encabezados originales del archivo.
    pub headers: Vec<String>,
    /// Columnas que no se reconocieron y por tanto se ignoran.
    pub ignored_columns: Vec<String>,
    pub total_rows: u32,
    pub products_added: u32,
    pub products_updated: u32,
    /// Primeros errores (hasta 50); `errors_total` dice cuántos hay en total.
    pub errors: Vec<ImportRowError>,
    pub errors_total: u32,
    /// Primeras filas válidas, para mostrar una muestra.
    pub sample: Vec<CatalogPreviewRow>,
}

/// Resultado de una importación ya aplicada. Todo o nada: si hay un solo error,
/// no se escribe ninguna fila.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogImportReport {
    pub rows_read: u32,
    pub products_added: u32,
    pub products_updated: u32,
    pub categories_added: u32,
    /// Productos existentes cuya existencia cambió porque se pidió actualizarla.
    pub stock_updated: u32,
}

pub type SettingsMap = HashMap<String, String>;
