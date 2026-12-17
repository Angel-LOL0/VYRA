//! Capa Tauri: solo traduce comandos de la interfaz a llamadas de `vyra-core`.
//! Toda la lógica (permisos, transacciones, caja, inventario, respaldos…) vive en `vyra-core`,
//! donde está cubierta por pruebas automáticas.

mod raw_print;

use std::path::PathBuf;
use tauri::{Manager, State};
use vyra_core::*;

type P<'a> = State<'a, Pos>;

// ---------- Sesión y usuarios ----------

#[tauri::command(async)]
fn needs_setup(pos: P) -> Result<bool> {
    pos.needs_setup()
}
#[tauri::command(async)]
fn setup_first_admin(pos: P, username: String, display_name: String, password: String) -> Result<User> {
    pos.setup_first_admin(&username, &display_name, &password)
}
#[tauri::command(async)]
fn login(pos: P, username: String, password: String) -> Result<User> {
    pos.login(&username, &password)
}
#[tauri::command(async)]
fn logout(pos: P) -> Result<()> {
    pos.logout()
}
#[tauri::command]
fn current_user(pos: P) -> Option<User> {
    pos.current_user()
}
#[tauri::command(async)]
fn list_users(pos: P) -> Result<Vec<User>> {
    pos.list_users()
}
#[tauri::command(async)]
fn save_user(pos: P, input: UserInput) -> Result<i64> {
    pos.save_user(input)
}
#[tauri::command(async)]
fn change_password(pos: P, old: String, new: String) -> Result<()> {
    pos.change_password(&old, &new)
}
#[tauri::command(async)]
fn reset_admin_password(pos: P, username: String, new_password: String, confirm: String) -> Result<()> {
    pos.reset_admin_password(&username, &new_password, &confirm)
}

// ---------- Catálogo ----------

#[tauri::command(async)]
fn list_categories(pos: P) -> Result<Vec<Category>> {
    pos.list_categories()
}
#[tauri::command(async)]
fn save_category(pos: P, name: String) -> Result<i64> {
    pos.save_category(&name)
}
#[tauri::command(async)]
fn delete_category(pos: P, id: i64) -> Result<()> {
    pos.delete_category(id)
}
#[tauri::command(async)]
fn list_products(pos: P, search: Option<String>, include_inactive: Option<bool>) -> Result<Vec<Product>> {
    pos.list_products(search, include_inactive.unwrap_or(false))
}
#[tauri::command(async)]
fn get_product_by_code(pos: P, code: String) -> Result<Option<Product>> {
    pos.get_product_by_code(&code)
}
#[tauri::command(async)]
fn save_product(pos: P, input: ProductInput) -> Result<i64> {
    pos.save_product(input)
}
#[tauri::command(async)]
fn delete_product(pos: P, id: i64) -> Result<()> {
    pos.delete_product(id)
}

// ---------- Clientes ----------

#[tauri::command(async)]
fn list_customers(pos: P, search: Option<String>) -> Result<Vec<Customer>> {
    pos.list_customers(search)
}
#[tauri::command(async)]
fn save_customer(pos: P, input: CustomerInput) -> Result<i64> {
    pos.save_customer(input)
}
#[tauri::command(async)]
fn delete_customer(pos: P, id: i64) -> Result<()> {
    pos.delete_customer(id)
}

// ---------- Inventario ----------

#[tauri::command(async)]
fn adjust_stock(pos: P, product_id: i64, quantity: f64, kind: String, note: Option<String>) -> Result<()> {
    pos.adjust_stock(product_id, quantity, &kind, note)
}
#[tauri::command(async)]
fn list_stock_movements(pos: P, product_id: Option<i64>, limit: Option<i64>) -> Result<Vec<StockMovement>> {
    pos.list_stock_movements(product_id, limit)
}

// ---------- Ventas ----------

#[tauri::command(async)]
fn create_sale(pos: P, input: SaleInput) -> Result<SaleDetail> {
    pos.create_sale(input)
}
#[tauri::command(async)]
fn list_sales(pos: P, from: Option<String>, to: Option<String>, limit: Option<i64>) -> Result<Vec<Sale>> {
    pos.list_sales(from, to, limit)
}
#[tauri::command(async)]
fn get_sale(pos: P, id: i64) -> Result<SaleDetail> {
    pos.get_sale(id)
}
#[tauri::command(async)]
fn cancel_sale(pos: P, id: i64, reason: Option<String>) -> Result<()> {
    pos.cancel_sale(id, reason)
}

// ---------- Impresión ----------
// La impresión la hace la interfaz (diálogo del sistema). Solo se REGISTRA el resultado, y un
// error de impresión nunca modifica la venta.

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PrinterInfoDto {
    name: String,
    is_default: bool,
}

/// Lista las impresoras instaladas en el sistema (Windows). En otros SO devuelve lista vacía.
#[tauri::command(async)]
fn list_printers() -> std::result::Result<Vec<PrinterInfoDto>, String> {
    raw_print::list_printers().map(|items| {
        items
            .into_iter()
            .map(|p| PrinterInfoDto {
                name: p.name,
                is_default: p.is_default,
            })
            .collect()
    })
}

#[tauri::command(async)]
fn render_ticket(pos: P, sale_id: i64) -> Result<String> {
    pos.render_ticket(sale_id)
}
#[tauri::command(async)]
fn record_print(pos: P, sale_id: i64, ok: bool, error: Option<String>) -> Result<PrintJob> {
    pos.record_print(sale_id, if ok { Ok(()) } else { Err(error.unwrap_or_else(|| "Error de impresión".into())) })
}
#[tauri::command(async)]
fn list_print_jobs(pos: P, sale_id: i64) -> Result<Vec<PrintJob>> {
    pos.list_print_jobs(sale_id)
}

/// Impresión térmica directa (RAW/ESC-POS) a la impresora configurada en Ajustes.
/// Devuelve el trabajo registrado. Nunca altera la venta: si falla, queda un
/// `print_jobs` con error y la interfaz puede caer al diálogo del sistema.
///
/// `null` significa que el ticket salió pero no se pudo anotar en `print_jobs`;
/// en ese caso la interfaz **no** debe reintentar para no duplicar el papel.
#[tauri::command(async)]
fn print_escpos(pos: P, sale_id: i64, printer_name: String) -> Result<Option<PrintJob>> {
    pos.print_sale_escpos(sale_id, |bytes| raw_print::print_raw(&printer_name, bytes))
}

// ---------- Caja ----------

#[tauri::command(async)]
fn get_cash_session(pos: P) -> Result<Option<CashSession>> {
    pos.get_cash_session()
}
#[tauri::command(async)]
fn open_cash(pos: P, opening_amount: i64) -> Result<CashSession> {
    pos.open_cash(opening_amount)
}
#[tauri::command(async)]
fn cash_summary(pos: P, session_id: i64) -> Result<CashSummary> {
    pos.cash_summary(session_id)
}
#[tauri::command(async)]
fn add_cash_movement(pos: P, kind: String, amount: i64, reason: String) -> Result<()> {
    pos.add_cash_movement(&kind, amount, &reason)
}
#[tauri::command(async)]
fn close_cash(pos: P, counted: i64, note: Option<String>) -> Result<CashSummary> {
    pos.close_cash(counted, note)
}
#[tauri::command(async)]
fn list_cash_sessions(pos: P, limit: Option<i64>) -> Result<Vec<CashSession>> {
    pos.list_cash_sessions(limit)
}

// ---------- Reportes y ajustes ----------

#[tauri::command(async)]
fn get_dashboard(pos: P) -> Result<Dashboard> {
    pos.get_dashboard()
}
#[tauri::command(async)]
fn get_report(pos: P, days: i64) -> Result<Report> {
    pos.get_report(days)
}
#[tauri::command(async)]
fn get_settings(pos: P) -> Result<SettingsMap> {
    pos.get_settings()
}
#[tauri::command(async)]
fn save_settings(pos: P, values: SettingsMap) -> Result<()> {
    pos.save_settings(values)
}

// ---------- Sistema: verificación, bitácora, respaldos y perfil ----------

#[tauri::command(async)]
fn verify_integrity(pos: P) -> Result<VerifyReport> {
    pos.verify_integrity()
}
#[tauri::command(async)]
fn list_audit(pos: P, limit: Option<i64>) -> Result<Vec<AuditEntry>> {
    pos.list_audit(limit)
}
#[tauri::command(async)]
fn create_backup(pos: P, path: String) -> Result<()> {
    pos.create_backup(&PathBuf::from(path))
}
#[tauri::command(async)]
fn list_backups(pos: P) -> Result<Vec<BackupFile>> {
    pos.list_backups()
}
#[tauri::command(async)]
fn restore_backup(pos: P, path: String) -> Result<()> {
    pos.restore_backup(&PathBuf::from(path))
}
#[tauri::command(async)]
fn export_profile_to(pos: P, path: String) -> Result<()> {
    pos.export_profile_to(&PathBuf::from(path))
}
#[tauri::command(async)]
fn import_profile_from(pos: P, path: String) -> Result<ImportReport> {
    pos.import_profile_from(&PathBuf::from(path))
}

// ---------- Catálogo: importar/exportar CSV y Excel ----------

#[tauri::command(async)]
fn preview_catalog_import(pos: P, path: String) -> Result<CatalogImportPreview> {
    pos.preview_catalog_import(&PathBuf::from(path))
}
#[tauri::command(async)]
fn import_catalog_from(pos: P, path: String, update_stock: bool) -> Result<CatalogImportReport> {
    pos.import_catalog_from(&PathBuf::from(path), update_stock)
}
/// Devuelve cuántos productos se exportaron.
#[tauri::command(async)]
fn export_catalog_to(pos: P, path: String) -> Result<u32> {
    pos.export_catalog_to(&PathBuf::from(path))
}
#[tauri::command(async)]
fn write_catalog_template(pos: P, path: String) -> Result<()> {
    pos.write_catalog_template(&PathBuf::from(path))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // PRIMER plugin: si VYRA ya está abierto, esta instancia se cierra antes
        // de que los demás plugins inicialicen y se trae al frente la ventana
        // existente. Así no hay dos ventanas ni dos carritos sobre el mismo stock.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        // Actualizador: el plugin queda disponible, pero la interfaz solo lo usa
        // cuando el administrador activa las actualizaciones (por defecto, apagado).
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            // La base de datos y los respaldos automáticos viven en la carpeta de datos de la
            // app (por usuario del sistema). Nada de esto requiere Internet.
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let pos = Pos::open(&dir.join("pos.db"), Some(dir.join("backups")))?;
            app.manage(pos);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            needs_setup,
            setup_first_admin,
            login,
            logout,
            current_user,
            list_users,
            save_user,
            change_password,
            reset_admin_password,
            list_categories,
            save_category,
            delete_category,
            list_products,
            get_product_by_code,
            save_product,
            delete_product,
            list_customers,
            save_customer,
            delete_customer,
            adjust_stock,
            list_stock_movements,
            create_sale,
            list_sales,
            get_sale,
            cancel_sale,
            render_ticket,
            record_print,
            list_print_jobs,
            print_escpos,
            list_printers,
            get_cash_session,
            open_cash,
            cash_summary,
            add_cash_movement,
            close_cash,
            list_cash_sessions,
            get_dashboard,
            get_report,
            get_settings,
            save_settings,
            verify_integrity,
            list_audit,
            create_backup,
            list_backups,
            restore_backup,
            export_profile_to,
            import_profile_from,
            preview_catalog_import,
            import_catalog_from,
            export_catalog_to,
            write_catalog_template,
        ])
        .run(tauri::generate_context!())
        .expect("error al ejecutar la aplicación Tauri");
}
