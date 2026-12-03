import { describe, expect, it } from "vitest";
import { errText } from "./errors";

describe("errText", () => {
  it("deja intacto un mensaje de texto", () => {
    expect(errText("Sin caja abierta")).toBe("Sin caja abierta");
  });

  it("extrae el mensaje de un Error", () => {
    expect(errText(new Error("falló la conexión"))).toBe("falló la conexión");
    expect(errText(new TypeError("tipo inválido"))).toBe("tipo inválido");
  });

  it("convierte cualquier otro valor a texto", () => {
    expect(errText(42)).toBe("42");
    expect(errText(null)).toBe("null");
    expect(errText(undefined)).toBe("undefined");
    expect(errText({ code: 7 })).toBe("[object Object]");
  });
});
