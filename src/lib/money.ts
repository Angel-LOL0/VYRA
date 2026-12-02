export const num = (s: string) => {
  const n = Number(String(s).replace(",", "."));
  return Number.isFinite(n) ? n : 0;
};

/**
 * Dinero: TODOS los importes que viajan entre la interfaz y el núcleo son enteros en la unidad
 * mínima (centavos): $25.99 ⇒ 2599. Solo se convierten a texto para mostrarse.
 *
 * `cents("25.99")` ⇒ 2599 sin pasar por decimales binarios (mitad hacia afuera de cero,
 * igual que el núcleo). Texto no numérico ⇒ 0.
 */
export const cents = (s: string): number => {
  const m = /^\s*([+-]?)(\d*)(?:[.,](\d*))?\s*$/.exec(String(s));
  if (!m || (m[2] === "" && (m[3] ?? "") === "")) return 0;
  const frac = (m[3] ?? "").padEnd(3, "0");
  const value = Number(m[2] || "0") * 100 + Number(frac.slice(0, 2)) + (frac[2] >= "5" ? 1 : 0);
  return m[1] === "-" ? -value : value;
};

/** 2599 ⇒ "25.99" (para campos de captura). */
export const centsToInput = (c: number): string => {
  const a = Math.abs(Math.round(c));
  return `${c < 0 ? "-" : ""}${Math.floor(a / 100)}.${String(a % 100).padStart(2, "0")}`;
};

/** Importe de una partida: precio (centavos) × cantidad, redondeado a centavos. */
export const lineAmount = (unitPriceCents: number, quantity: number): number => Math.round(unitPriceCents * quantity);

export const fmtQty = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(2));
