import type { ReactNode } from "react";

export function Banner({
  children,
  ok,
  className = "",
}: {
  children: ReactNode;
  ok?: boolean;
  className?: string;
}) {
  return <div className={`banner ${ok ? "okbox" : ""} ${className}`.trim()}>{children}</div>;
}
