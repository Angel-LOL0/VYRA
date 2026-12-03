import { describe, expect, it } from "vitest";
import { fmtDate, MOVEMENT_LABEL, PAYMENT_LABEL, ROLE_LABEL, today } from "./format";

describe("fmtDate", () => {
  it("recorta la marca de tiempo a fecha y hora", () => {
    expect(fmtDate("2026-12-02T10:25:12Z")).toBe("2026-12-02T10:25");
    expect(fmtDate("2026-12-02 10:25:12")).toBe("2026-12-02 10:25");
  });

  it("usa un guion cuando no hay fecha", () => {
    expect(fmtDate(null)).toBe("—");
    expect(fmtDate("")).toBe("—");
  });
});

describe("today", () => {
  it("devuelve la fecha local en formato ISO corto", () => {
    expect(today()).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    expect(today()).toBe(new Date().toLocaleDateString("en-CA"));
  });
});

describe("etiquetas", () => {
  it("traduce roles, métodos de pago y movimientos", () => {
    expect(ROLE_LABEL.admin).toBe("Administrador");
    expect(ROLE_LABEL.cashier).toBe("Cajero");
    expect(PAYMENT_LABEL.cash).toBe("Efectivo");
    expect(PAYMENT_LABEL.card).toBe("Tarjeta");
    expect(PAYMENT_LABEL.transfer).toBe("Transferencia");
    expect(MOVEMENT_LABEL.purchase).toBe("Entrada");
    expect(MOVEMENT_LABEL.waste).toBe("Merma");
    expect(MOVEMENT_LABEL.sale).toBe("Venta");
  });
});
