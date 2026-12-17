import { invoke } from "@tauri-apps/api/core";
import type {
  AuditEntry,
  BackupFile,
  CashSession,
  CashSummary,
  CatalogImportPreview,
  CatalogImportReport,
  Category,
  Customer,
  CustomerInput,
  Dashboard,
  ImportReport,
  PrintJob,
  PrinterInfo,
  Product,
  ProductInput,
  Report,
  Sale,
  SaleDetail,
  SaleInput,
  Settings,
  StockMovement,
  User,
  UserInput,
  VerifyReport,
} from "./types";

// Cada función corresponde 1:1 con un #[tauri::command] en src-tauri/src/lib.rs.
// Los argumentos en camelCase se mapean a los parámetros snake_case de Rust.
export const api = {
  // sesión y usuarios
  needsSetup: () => invoke<boolean>("needs_setup"),
  setupFirstAdmin: (username: string, displayName: string, password: string) =>
    invoke<User>("setup_first_admin", { username, displayName, password }),
  login: (username: string, password: string) => invoke<User>("login", { username, password }),
  logout: () => invoke<void>("logout"),
  currentUser: () => invoke<User | null>("current_user"),
  listUsers: () => invoke<User[]>("list_users"),
  saveUser: (input: UserInput) => invoke<number>("save_user", { input }),
  changePassword: (oldPassword: string, newPassword: string) =>
    invoke<void>("change_password", { old: oldPassword, new: newPassword }),
  resetAdminPassword: (username: string, newPassword: string, confirm: string) =>
    invoke<void>("reset_admin_password", { username, newPassword, confirm }),

  // catálogo
  listCategories: () => invoke<Category[]>("list_categories"),
  saveCategory: (name: string) => invoke<number>("save_category", { name }),
  deleteCategory: (id: number) => invoke<void>("delete_category", { id }),
  listProducts: (search?: string, includeInactive = false) =>
    invoke<Product[]>("list_products", { search: search ?? null, includeInactive }),
  getProductByCode: (code: string) => invoke<Product | null>("get_product_by_code", { code }),
  saveProduct: (input: ProductInput) => invoke<number>("save_product", { input }),
  deleteProduct: (id: number) => invoke<void>("delete_product", { id }),
  /** Lee el archivo y devuelve la vista previa; no escribe nada. */
  previewCatalogImport: (path: string) =>
    invoke<CatalogImportPreview>("preview_catalog_import", { path }),
  /** Aplica la importación (todo o nada). `updateStock` pisa existencias existentes. */
  importCatalogFrom: (path: string, updateStock: boolean) =>
    invoke<CatalogImportReport>("import_catalog_from", { path, updateStock }),
  /** Exporta el catálogo activo; devuelve cuántos productos se escribieron. */
  exportCatalogTo: (path: string) => invoke<number>("export_catalog_to", { path }),
  writeCatalogTemplate: (path: string) => invoke<void>("write_catalog_template", { path }),

  // clientes
  listCustomers: (search?: string) => invoke<Customer[]>("list_customers", { search: search ?? null }),
  saveCustomer: (input: CustomerInput) => invoke<number>("save_customer", { input }),
  deleteCustomer: (id: number) => invoke<void>("delete_customer", { id }),

  // inventario
  adjustStock: (productId: number, quantity: number, kind: string, note: string | null) =>
    invoke<void>("adjust_stock", { productId, quantity, kind, note }),
  listStockMovements: (productId?: number, limit = 200) =>
    invoke<StockMovement[]>("list_stock_movements", { productId: productId ?? null, limit }),

  // ventas
  createSale: (input: SaleInput) => invoke<SaleDetail>("create_sale", { input }),
  listSales: (from?: string, to?: string, limit = 300) =>
    invoke<Sale[]>("list_sales", { from: from ?? null, to: to ?? null, limit }),
  getSale: (id: number) => invoke<SaleDetail>("get_sale", { id }),
  cancelSale: (id: number, reason: string | null) => invoke<void>("cancel_sale", { id, reason }),

  // impresión
  renderTicket: (saleId: number) => invoke<string>("render_ticket", { saleId }),
  /**
   * Envío directo ESC/POS (RAW) a la impresora térmica configurada. Registra el resultado.
   * `null` = el ticket salió pero no se pudo anotar: no reintentar para no duplicarlo.
   */
  printEscpos: (saleId: number, printerName: string) =>
    invoke<PrintJob | null>("print_escpos", { saleId, printerName }),
  /** `error` = null si se imprimió bien; con texto, el intento queda anotado como fallido. */
  recordPrint: (saleId: number, error: string | null) =>
    invoke<PrintJob>("record_print", { saleId, ok: error === null, error }),
  listPrintJobs: (saleId: number) => invoke<PrintJob[]>("list_print_jobs", { saleId }),
  /** Impresoras instaladas en el sistema (Windows). */
  listPrinters: () => invoke<PrinterInfo[]>("list_printers"),

  // caja
  getCashSession: () => invoke<CashSession | null>("get_cash_session"),
  openCash: (openingAmount: number) => invoke<CashSession>("open_cash", { openingAmount }),
  cashSummary: (sessionId: number) => invoke<CashSummary>("cash_summary", { sessionId }),
  addCashMovement: (kind: "in" | "out", amount: number, reason: string) =>
    invoke<void>("add_cash_movement", { kind, amount, reason }),
  closeCash: (counted: number, note: string | null) => invoke<CashSummary>("close_cash", { counted, note }),
  listCashSessions: (limit = 50) => invoke<CashSession[]>("list_cash_sessions", { limit }),

  // reportes y ajustes
  getDashboard: () => invoke<Dashboard>("get_dashboard"),
  getReport: (days: number) => invoke<Report>("get_report", { days }),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (values: Settings) => invoke<void>("save_settings", { values }),

  // sistema
  verifyIntegrity: () => invoke<VerifyReport>("verify_integrity"),
  listAudit: (limit = 300) => invoke<AuditEntry[]>("list_audit", { limit }),
  createBackup: (path: string) => invoke<void>("create_backup", { path }),
  listBackups: () => invoke<BackupFile[]>("list_backups"),
  restoreBackup: (path: string) => invoke<void>("restore_backup", { path }),
  exportProfileTo: (path: string) => invoke<void>("export_profile_to", { path }),
  importProfileFrom: (path: string) => invoke<ImportReport>("import_profile_from", { path }),
};
