import type { ReactNode } from "react";

export function Banner({ children, ok }: { children: ReactNode; ok?: boolean }) {
  return <div className={`banner ${ok ? "okbox" : ""}`.trim()}>{children}</div>;
}
