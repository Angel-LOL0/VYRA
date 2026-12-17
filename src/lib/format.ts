import type { PaymentMethod } from "../types";

export const fmtDate = (s: string | null) => (s ? s.slice(0, 16) : "—");

export const today = () => new Date().toLocaleDateString("en-CA"); // YYYY-MM-DD en hora local

export const ROLE_LABEL: Record<string, string> = { admin: "Administrador", cashier: "Cajero" };

export const PAYMENT_LABEL: Record<PaymentMethod, string> = {
  cash: "Efectivo",
  card: "Tarjeta",
  transfer: "Transferencia",
};

export const MOVEMENT_LABEL: Record<string, string> = {
  initial: "Inventario inicial",
  purchase: "Entrada",
  adjustment: "Ajuste",
  waste: "Merma",
  sale: "Venta",
  return: "Devolución",
};


export function fmtQty(n: number): string {
  if (!Number.isFinite(n)) return "0";
  const rounded = Math.round(n * 1000) / 1000;
  if (Number.isInteger(rounded)) return String(rounded);
  return rounded.toLocaleString("es-MX", { minimumFractionDigits: 0, maximumFractionDigits: 3 });
}

export function unitLabel(unit?: string): string {
  switch (unit) {
    case "kg":
      return "kg";
    case "g":
      return "g";
    case "l":
      return "L";
    case "ml":
      return "ml";
    case "pz":
    default:
      return "pz";
  }
}

export function unitName(unit?: string): string {
  switch (unit) {
    case "kg":
      return "Kilo";
    case "g":
      return "Gramo";
    case "l":
      return "Litro";
    case "ml":
      return "Mililitro";
    case "pz":
    default:
      return "Pieza";
  }
}

export function isDecimalUnit(unit?: string): boolean {
  return unit === "kg" || unit === "g" || unit === "l" || unit === "ml";
}

/** Sugerencia de SKU a partir del nombre (regla: 2 letras por palabra + n?meros/unidad, may?sculas). */
export function suggestSku(name: string): string {
  const fold = (c: string) => {
    const l = c.toLowerCase();
    const map: Record<string, string> = {
      "\u00e1":"a","\u00e0":"a","\u00e4":"a","\u00e2":"a",
      "\u00e9":"e","\u00e8":"e","\u00eb":"e","\u00ea":"e",
      "\u00ed":"i","\u00ec":"i","\u00ef":"i","\u00ee":"i",
      "\u00f3":"o","\u00f2":"o","\u00f6":"o","\u00f4":"o",
      "\u00fa":"u","\u00f9":"u","\u00fc":"u","\u00fb":"u",
      "\u00f1":"n"
    };
    return map[l] ?? l;
  };
  // split on non-alphanumeric (unicode letters/digits)
  const tokens = name.match(/[\p{L}\p{N}]+/gu) ?? [];
  const parts: string[] = [];
  for (const t of tokens) {
    const hasLetter = /\p{L}/u.test(t);
    const hasDigit = /\p{N}/u.test(t);
    if (!hasLetter && hasDigit) { parts.push(t.toUpperCase()); continue; }
    if (hasLetter && hasDigit) {
      const digits = (t.match(/\p{N}/gu) ?? []).join("");
      const letters = (t.match(/\p{L}/gu) ?? []).map(fold).join("").toUpperCase();
      parts.push(digits + letters);
      continue;
    }
    const letters = (t.match(/\p{L}/gu) ?? []).map(fold).join("").toUpperCase();
    if (letters) parts.push(letters.slice(0, 2));
  }
  let sku = parts.join("-") || "PROD";
  if (sku.length > 24) sku = sku.slice(0, 24);
  return sku;
}
