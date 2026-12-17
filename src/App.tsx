import { useMemo, useState } from "react";
import { useApp } from "./context";
import { errText, ROLE_LABEL } from "./lib";
import type { PageKey } from "./types";
import Auth from "./pages/Auth/Auth";
import Sales from "./pages/Sales/Sales";
import Products from "./pages/Products/Products";
import Inventory from "./pages/Inventory/Inventory";
import Customers from "./pages/Customers/Customers";
import Cash from "./pages/Cash/Cash";
import History from "./pages/History/History";
import Reports from "./pages/Reports/Reports";
import SettingsPage from "./pages/Settings/SettingsPage";
import System from "./pages/System/System";

const NAV: { key: PageKey; label: string; icon: string; admin?: boolean }[] = [
  { key: "sales", label: "Venta", icon: "◉" },
  { key: "products", label: "Productos", icon: "◈" },
  { key: "inventory", label: "Inventario", icon: "▦" },
  { key: "customers", label: "Clientes", icon: "☺" },
  { key: "cash", label: "Caja", icon: "$" },
  { key: "history", label: "Historial", icon: "↺" },
  { key: "reports", label: "Reportes", icon: "▤" },
  { key: "settings", label: "Ajustes", icon: "⚙", admin: true },
  { key: "system", label: "Sistema", icon: "⛭", admin: true },
];

function Shell() {
  const { user, isAdmin, logout, settings, toast } = useApp();
  const [page, setPage] = useState<PageKey>("sales");
  const items = useMemo(() => NAV.filter((n) => !n.admin || isAdmin), [isAdmin]);
  const business = settings.business_name || "VYRA";

  const doLogout = async () => {
    try {
      await logout();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand" title={business}>
          {business}
        </div>
        <nav>
          {items.map((n) => (
            <button
              key={n.key}
              className={`nav-item ${page === n.key ? "active" : ""}`}
              onClick={() => setPage(n.key)}
            >
              <span className="nav-icon">{n.icon}</span>
              {n.label}
            </button>
          ))}
        </nav>
        <div className="sidebar-foot">
          <div className="sidebar-user">
            <strong>{user?.displayName}</strong>
            <small className="muted">{user ? ROLE_LABEL[user.role] : ""}</small>
          </div>
          <button className="btn ghost small" onClick={doLogout}>
            Cerrar sesión
          </button>
        </div>
      </aside>
      <main className="content">
        {page === "sales" && <Sales goTo={setPage} />}
        {page === "products" && <Products />}
        {page === "inventory" && <Inventory />}
        {page === "customers" && <Customers />}
        {page === "cash" && <Cash />}
        {page === "history" && <History />}
        {page === "reports" && <Reports />}
        {page === "settings" && <SettingsPage />}
        {page === "system" && <System />}
      </main>
    </div>
  );
}

export default function App() {
  const { phase } = useApp();
  if (phase === "loading") return <div className="auth muted">Cargando…</div>;
  if (phase === "ready") return <Shell />;
  return <Auth />;
}
