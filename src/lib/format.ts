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
