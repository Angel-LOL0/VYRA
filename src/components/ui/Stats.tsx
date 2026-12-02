import type { ReactNode } from "react";

/** Tarjeta de métrica. `tone="accent"` resalta el borde; `valueClass` colorea el valor. */
export function Stat({
  label,
  value,
  hint,
  tone,
  valueClass,
}: {
  label: ReactNode;
  value: ReactNode;
  hint?: ReactNode;
  tone?: "accent";
  valueClass?: string;
}) {
  return (
    <div className={`card ${tone === "accent" ? "accent" : ""}`.trim()}>
      <span className="muted">{label}</span>
      <strong className={valueClass}>{value}</strong>
      {hint && <small className="muted">{hint}</small>}
    </div>
  );
}

export function Stats({ children }: { children: ReactNode }) {
  return <div className="cards">{children}</div>;
}
