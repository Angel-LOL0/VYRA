import type { ReactNode } from "react";

/** Fila de botones al pie de un modal o formulario. */
export function FormActions({ children, className = "" }: { children: ReactNode; className?: string }) {
  return <div className={`modal-actions ${className}`.trim()}>{children}</div>;
}
