export type ToastKind = "ok" | "err";

export interface ToastItem {
  id: number;
  msg: string;
  kind: ToastKind;
}

export function Toasts({ items }: { items: ToastItem[] }) {
  return (
    <div className="toasts">
      {items.map((t) => (
        <div key={t.id} className={`toast ${t.kind}`}>
          {t.msg}
        </div>
      ))}
    </div>
  );
}
