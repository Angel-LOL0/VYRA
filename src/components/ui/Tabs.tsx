import type { ReactNode } from "react";

export interface TabItem<T extends string | number> {
  key: T;
  label: ReactNode;
}

/** Grupo de chips de selección: `.tabs` por defecto, `.chips` para filtros. */
export function Tabs<T extends string | number>({
  items,
  value,
  onChange,
  variant = "tabs",
}: {
  items: TabItem<T>[];
  value: T | null;
  onChange: (key: T) => void;
  variant?: "tabs" | "chips" | "pay-methods";
}) {
  return (
    <div className={variant}>
      {items.map((item) => (
        <button
          key={item.key}
          className={`chip ${value === item.key ? "active" : ""}`}
          onClick={() => onChange(item.key)}
        >
          {item.label}
        </button>
      ))}
    </div>
  );
}
