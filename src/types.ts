export type PageKey =
  | "sales"
  | "products"
  | "inventory"
  | "customers"
  | "cash"
  | "history"
  | "reports"
  | "settings"
  | "system";

/**
 * IMPORTES: todo campo de dinero (price, cost, total, amount…) es un ENTERO en centavos
 * ($25.99 ⇒ 2599). Cantidades (quantity, stock) y porcentajes (taxRate) NO son dinero.
 */
export type Role = "admin" | "cashier";
export type PaymentMethod = "cash" | "card" | "transfer";

export interface User {
  id: number;
  username: string;
  displayName: string;
  role: Role;
  active: boolean;
}

export interface UserInput {
  id?: number;
  username: string;
  displayName: string;
  role: Role;
  password?: string | null;
  active: boolean;
}

export interface Category {
  id: number;
  name: string;
}

export interface Product {
  id: number;
  sku: string | null;
  barcode: string | null;
  name: string;
  categoryId: number | null;
  categoryName: string | null;
  price: number;
  cost: number;
  stock: number;
  minStock: number;
  taxRate: number;
  trackStock: boolean;
  active: boolean;
}

export type ProductInput = Omit<Product, "id" | "categoryName"> & { id?: number };

export interface Customer {
  id: number;
  name: string;
  phone: string | null;
  email: string | null;
  address: string | null;
  totalSpent: number;
}

export interface CustomerInput {
  id?: number;
  name: string;
  phone: string | null;
  email: string | null;
  address: string | null;
}

export interface StockMovement {
  id: number;
  productId: number;
  productName: string;
  kind: string;
  quantity: number;
  note: string | null;
  userName: string | null;
  createdAt: string;
}

export interface SaleItemInput {
  productId: number;
  quantity: number;
  unitPrice: number;
  discount: number;
}

export interface SaleInput {
  /** Identificador único de la operación de cobro: reenviarlo nunca crea una segunda venta. */
  clientToken: string;
  customerId: number | null;
  items: SaleItemInput[];
  discount: number;
  paymentMethod: PaymentMethod;
  amountPaid: number;
  note: string | null;
}

export interface Sale {
  id: number;
  folio: string;
  customerId: number | null;
  customerName: string | null;
  userId: number | null;
  cashier: string | null;
  subtotal: number;
  discount: number;
  tax: number;
  total: number;
  paymentMethod: PaymentMethod;
  amountPaid: number;
  changeAmount: number;
  status: "completed" | "cancelled";
  createdAt: string;
  note: string | null;
}

export interface SaleItem {
  productId: number | null;
  name: string;
  quantity: number;
  unitPrice: number;
  discount: number;
  taxRate: number;
  total: number;
}

export interface PaymentRow {
  method: PaymentMethod;
  amount: number;
  tendered: number;
  changeAmount: number;
}

export interface SaleDetail extends Sale {
  items: SaleItem[];
  payments: PaymentRow[];
  /** true si la operación ya estaba registrada (reintento / doble clic). */
  replayed: boolean;
}

export interface PrintJob {
  id: number;
  saleId: number;
  status: "ok" | "error";
  error: string | null;
  createdAt: string;
}

export interface CashSession {
  id: number;
  openedAt: string;
  closedAt: string | null;
  openedBy: number | null;
  openedByName: string | null;
  openingAmount: number;
  closingAmount: number | null;
  expectedAmount: number | null;
  difference: number | null;
  status: "open" | "closed";
  note: string | null;
}

export interface CashMovement {
  id: number;
  kind: "in" | "out";
  amount: number;
  reason: string;
  userName: string | null;
  createdAt: string;
}

export interface CashSummary {
  session: CashSession;
  cashSales: number;
  cardSales: number;
  transferSales: number;
  cashIn: number;
  cashOut: number;
  expected: number;
  salesCount: number;
  movements: CashMovement[];
}

export interface Dashboard {
  todayTotal: number;
  todayCount: number;
  monthTotal: number;
  lowStockCount: number;
  inventoryValue: number;
}

export interface Report {
  totals: { total: number; count: number; tax: number; discount: number; profit: number };
  byDay: { day: string; total: number; count: number }[];
  topProducts: { name: string; quantity: number; total: number }[];
  byPayment: { method: PaymentMethod; total: number; count: number }[];
}

export type Settings = Record<string, string>;

export interface AuditEntry {
  id: number;
  username: string | null;
  action: string;
  detail: string;
  createdAt: string;
  title: string;
  summary: string;
  level: "info" | "ok" | "warn" | "alert";
  category: string;
}

export interface Issue {
  kind: string;
  reference: string;
  detail: string;
}

export interface VerifyReport {
  ok: boolean;
  checkedProducts: number;
  checkedSales: number;
  checkedSessions: number;
  issues: Issue[];
}

export interface BackupFile {
  name: string;
  path: string;
  size: number;
}

export interface ImportReport {
  settingsUpdated: number;
  categoriesAdded: number;
  productsAdded: number;
  productsUpdated: number;
  customersAdded: number;
}

// ---------- Importación de inventario (CSV / Excel) ----------

/** Fila del archivo que no se puede importar (número de fila tal como se ve en Excel). */
export interface ImportRowError {
  row: number;
  message: string;
}

export interface CatalogPreviewRow {
  row: number;
  name: string;
  action: "create" | "update";
  price: number;
}

/** Lo que se crearía/actualizaría al importar; no se ha escrito nada todavía. */
export interface CatalogImportPreview {
  format: string;
  headers: string[];
  ignoredColumns: string[];
  totalRows: number;
  productsAdded: number;
  productsUpdated: number;
  errors: ImportRowError[];
  errorsTotal: number;
  sample: CatalogPreviewRow[];
}

export interface CatalogImportReport {
  rowsRead: number;
  productsAdded: number;
  productsUpdated: number;
  categoriesAdded: number;
  stockUpdated: number;
}
