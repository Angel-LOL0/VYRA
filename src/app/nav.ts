import type { PageKey } from "../types";

export interface NavItem {
  key: PageKey;
  label: string;
  icon: string;
  adminOnly?: boolean;
}

export const NAV: NavItem[] = [
  { key: "sales", label: "Venta", icon: "🛒" },
  { key: "cash", label: "Caja", icon: "💵" },
  { key: "history", label: "Historial", icon: "🧾" },
  { key: "customers", label: "Clientes", icon: "👥" },
  { key: "products", label: "Productos", icon: "🏷️", adminOnly: true },
  { key: "inventory", label: "Inventario", icon: "📦", adminOnly: true },
  { key: "reports", label: "Reportes", icon: "📊", adminOnly: true },
  { key: "system", label: "Sistema", icon: "🛡️", adminOnly: true },
  { key: "settings", label: "Ajustes", icon: "⚙️", adminOnly: true },
];
