import { beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { printSale } from "./print";

vi.mock("../api", () => ({ api: { recordPrint: vi.fn() } }));

const apiMock = vi.mocked(api);

const installPrint = (impl: () => void) => {
  Object.defineProperty(window, "print", { value: vi.fn(impl), writable: true, configurable: true });
};

beforeEach(() => {
  vi.clearAllMocks();
  apiMock.recordPrint.mockResolvedValue({} as never);
});

describe("printSale", () => {
  it("imprime y anota el intento como correcto", async () => {
    installPrint(() => {});
    const toast = vi.fn();

    await printSale(7, toast);

    expect(window.print).toHaveBeenCalledTimes(1);
    expect(apiMock.recordPrint).toHaveBeenCalledWith(7, null);
    expect(toast).not.toHaveBeenCalled();
  });

  it("avisa si la impresión falla y anota el error sin tocar la venta", async () => {
    installPrint(() => {
      throw new Error("sin impresora");
    });
    const toast = vi.fn();

    await printSale(9, toast);

    expect(apiMock.recordPrint).toHaveBeenCalledWith(9, "sin impresora");
    expect(toast).toHaveBeenCalledTimes(1);
    expect(toast.mock.calls[0][0]).toContain("No se pudo imprimir (sin impresora)");
    expect(toast.mock.calls[0][1]).toBe("err");
  });

  it("no propaga el fallo al registrar el intento", async () => {
    installPrint(() => {});
    apiMock.recordPrint.mockRejectedValue(new Error("bd ocupada"));

    await expect(printSale(3, vi.fn())).resolves.toBeUndefined();
  });
});
