import type { ReactNode } from "react";

/** Contenedor estándar de las páginas (ancho máximo y separación vertical). */
export function Page({ children }: { children: ReactNode }) {
  return <div className="page">{children}</div>;
}

/** Cabecera de página. `actions` se pasa ya envuelto en `.toolbar`/`.tabs` según convenga. */
export function PageHeader({ title, actions }: { title: ReactNode; actions?: ReactNode }) {
  return (
    <header className="page-head">
      <h2>{title}</h2>
      {actions}
    </header>
  );
}
