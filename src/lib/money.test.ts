import { describe, expect, it } from "vitest";
import { cents, centsToInput, lineAmount, num } from "./money";
import { fmtQty } from "./format";

describe("cents", () => {
  it("convierte texto decimal a centavos sin decimales binarios", () => {
    expect(cents("25.99")).toBe(2599);
    expect(cents("0.10")).toBe(10);
    expect(cents("1000")).toBe(100000);
  });

  it("acepta coma decimal y espacios", () => {
    expect(cents("25,99")).toBe(2599);
    expect(cents("  7,5  ")).toBe(750);
    expect(cents("1,005")).toBe(101);
  });

  it("redondea el tercer decimal hacia afuera de cero", () => {
    expect(cents("0.004")).toBe(0);
    expect(cents("0.005")).toBe(1);
    expect(cents("1.999")).toBe(200);
    expect(cents("-0.005")).toBe(-1);
  });

  it("conserva el signo", () => {
    expect(cents("-25.99")).toBe(-2599);
    expect(cents("+3")).toBe(300);
  });

  it("devuelve 0 para texto no numérico o vacío", () => {
    expect(cents("")).toBe(0);
    expect(cents("abc")).toBe(0);
    expect(cents(".")).toBe(0);
    expect(cents(",")).toBe(0);
    expect(cents("12x")).toBe(0);
  });

  it("tolera un punto final sin decimales", () => {
    expect(cents("1.")).toBe(100);
  });
});

describe("centsToInput", () => {
  it("formatea centavos como importe con dos decimales", () => {
    expect(centsToInput(2599)).toBe("25.99");
    expect(centsToInput(100)).toBe("1.00");
    expect(centsToInput(5)).toBe("0.05");
    expect(centsToInput(0)).toBe("0.00");
    expect(centsToInput(-2599)).toBe("-25.99");
  });

  it("ida y vuelta exacta para valores enteros de centavos", () => {
    for (const value of [0, 1, 5, 99, 100, 2599, 123456, -700]) {
      expect(cents(centsToInput(value))).toBe(value);
    }
  });
});

describe("lineAmount", () => {
  it("multiplica precio unitario por cantidad y redondea a centavos", () => {
    expect(lineAmount(2599, 2)).toBe(5198);
    expect(lineAmount(1000, 1)).toBe(1000);
    expect(lineAmount(333, 1.5)).toBe(500);
    expect(lineAmount(1, 0.5)).toBe(1);
    expect(lineAmount(2599, 0)).toBe(0);
  });
});

describe("num", () => {
  it("interpreta coma o punto como separador decimal", () => {
    expect(num("1,5")).toBe(1.5);
    expect(num("1.5")).toBe(1.5);
    expect(num(" 7 ")).toBe(7);
  });

  it("devuelve 0 cuando no es numérico", () => {
    expect(num("abc")).toBe(0);
    expect(num("")).toBe(0);
    expect(num("Infinity")).toBe(0);
  });
});

describe("fmtQty", () => {
  it("muestra enteros sin decimales y fracciones compactas", () => {
    expect(fmtQty(1)).toBe("1");
    expect(fmtQty(0)).toBe("0");
    expect(fmtQty(1.5)).toBe("1.5");
    expect(fmtQty(0.25)).toBe("0.25");
    expect(fmtQty(0.125)).toBe("0.125");
  });
});
