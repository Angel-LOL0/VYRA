import type { NavItem } from "./nav";
import type { PageKey, User } from "../types";

export function Sidebar({
  brand,
  items,
  page,
  onPage,
  user,
  roleLabel,
  onPassword,
  onLogout,
}: {
  brand: string;
  items: NavItem[];
  page: PageKey;
  onPage: (page: PageKey) => void;
  user: User | null;
  roleLabel: string;
  onPassword: () => void;
  onLogout: () => void;
}) {
  return (
    <aside className="sidebar">
      <div className="brand">{brand || "VYRA"}</div>
      <nav>
        {items.map((item) => (
          <button
            key={item.key}
            className={`nav-item ${page === item.key ? "active" : ""}`}
            onClick={() => onPage(item.key)}
          >
            <span className="nav-icon">{item.icon}</span>
            {item.label}
          </button>
        ))}
      </nav>
      <div className="sidebar-foot">
        <div className="who">
          <strong>{user?.displayName}</strong>
          <small className="muted">{roleLabel}</small>
        </div>
        <button className="btn small" onClick={onPassword}>
          Contraseña
        </button>
        <button className="btn small" onClick={onLogout}>
          Cerrar sesión
        </button>
      </div>
    </aside>
  );
}
