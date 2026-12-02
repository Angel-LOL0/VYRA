import { useEffect, useState } from "react";
import { AppProvider, useApp } from "./context";
import type { PageKey } from "./types";
import { NAV } from "./app/nav";
import { PasswordModal } from "./app/PasswordModal";
import { Sidebar } from "./app/Sidebar";
import Auth from "./pages/Auth/Auth";
import Sales from "./pages/Sales/Sales";
import Products from "./pages/Products/Products";
import Inventory from "./pages/Inventory/Inventory";
import Customers from "./pages/Customers/Customers";
import Cash from "./pages/Cash/Cash";
import History from "./pages/History/History";
import Reports from "./pages/Reports/Reports";
import System from "./pages/System/System";
import SettingsPage from "./pages/Settings/SettingsPage";

function Shell() {
  const [page, setPage] = useState<PageKey>("sales");
  const [pwd, setPwd] = useState(false);
  const { settings, user, isAdmin, logout } = useApp();
  const nav = NAV.filter((n) => isAdmin || !n.adminOnly);

  // Si cambia el usuario, vuelve a la pantalla de venta.
  useEffect(() => setPage("sales"), [user?.id]);

  return (
    <div className="app">
      <Sidebar
        brand={settings.business_name || "VYRA"}
        items={nav}
        page={page}
        onPage={setPage}
        user={user}
        roleLabel={isAdmin ? "Administrador" : "Cajero"}
        onPassword={() => setPwd(true)}
        onLogout={logout}
      />
      <main className="content">
        {/* key={page} remonta la página para refrescar sus datos al entrar */}
        {page === "sales" && <Sales key="sales" goTo={setPage} />}
        {page === "products" && <Products key="products" />}
        {page === "inventory" && <Inventory key="inventory" />}
        {page === "customers" && <Customers key="customers" />}
        {page === "cash" && <Cash key="cash" />}
        {page === "history" && <History key="history" />}
        {page === "reports" && <Reports key="reports" />}
        {page === "system" && <System key="system" />}
        {page === "settings" && <SettingsPage key="settings" />}
      </main>
      {pwd && <PasswordModal onClose={() => setPwd(false)} />}
    </div>
  );
}

function Gate() {
  const { user } = useApp();
  return user ? <Shell /> : <Auth />;
}

export default function App() {
  return (
    <AppProvider>
      <Gate />
    </AppProvider>
  );
}
