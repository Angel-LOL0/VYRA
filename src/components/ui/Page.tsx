import type { ReactNode } from "react";

/** Contenedor estándar de las páginas (ancho máximo y separación vertical). */
export function Page({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return <div className={`page ${className}`.trim()}>{children}</div>;
}

/** Cabecera de página. `actions` se pasa ya envuelto en `.toolbar`/`.tabs` según convenga. */
export function PageHeader({
  title,
  actions,
  className = "",
}: {
  title: ReactNode;
  actions?: ReactNode;
  className?: string;
}) {
  return (
    <header className={`page-head ${className}`.trim()}>
      <h2>{title}</h2>
      {actions}
    </header>
  );
}
