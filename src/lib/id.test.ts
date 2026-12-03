import { afterEach, describe, expect, it, vi } from "vitest";
import { newToken } from "./id";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("newToken", () => {
  it("usa randomUUID cuando está disponible", () => {
    vi.stubGlobal("crypto", { randomUUID: () => "11111111-2222-3333-4444-555555555555" });
    expect(newToken()).toBe("11111111-2222-3333-4444-555555555555");
  });

  it("genera un UUID válido y distinto en cada llamada", () => {
    const tokens = new Set(Array.from({ length: 200 }, () => newToken()));
    expect(tokens.size).toBe(200);
    for (const token of tokens) expect(token).toMatch(UUID);
  });

  it("cae a getRandomValues cuando no hay randomUUID", () => {
    vi.stubGlobal("crypto", {
      getRandomValues: (buffer: Uint8Array) => {
        buffer.fill(0xab);
        return buffer;
      },
    });
    expect(newToken()).toBe("ab".repeat(16));
  });

  it("sigue generando un token sin crypto disponible", () => {
    vi.stubGlobal("crypto", undefined);
    const token = newToken();
    expect(token).toMatch(/^[0-9a-f]{32}$/);
  });
});
