import { beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { printSale } from "./print";

vi.mock("../api", () => ({
  api: { recordPrint: vi.fn(), printEscpos: vi.fn() },
}));

const apiMock = vi.mocked(api);

const installPrint = (impl: () => void) => {
  Object.defineProperty(window, "print", { value: vi.fn(impl), writable: true, configurable: true });
};

beforeEach(() => {
  vi.clearAllMocks();
  apiMock.recordPrint.mockResolvedValue({} as never);
  apiMock.printEscpos.mockResolvedValue({} as never);
});

describe("printSale", () => {
  it("sin impresora configurada usa el diálogo del sistema y registra el intento", async () => {
    installPrint(() => {});
    const toast = vi.fn();

    await printSale(7, undefined, toast);

    expect(window.print).toHaveBeenCalledTimes(1);
    expect(apiMock.printEscpos).not.toHaveBeenCalled();
    expect(apiMock.recordPrint).toHaveBeenCalledWith(7, null);
    expect(toast).not.toHaveBeenCalled();
  });

  it("avisa si el diálogo falla y anota el error sin tocar la venta", async () => {
    installPrint(() => {
      throw new Error("sin impresora");
    });
    const toast = vi.fn();

    await printSale(9, "", toast);

    expect(apiMock.recordPrint).toHaveBeenCalledWith(9, "sin impresora");
    expect(toast).toHaveBeenCalledTimes(1);
    expect(toast.mock.calls[0][0]).toContain("No se pudo imprimir (sin impresora)");
    expect(toast.mock.calls[0][1]).toBe("err");
  });

  it("con impresora térmica usa ESC/POS directo y no abre el diálogo", async () => {
    installPrint(() => {});
    const toast = vi.fn();

    await printSale(5, "EPSON TM-T20", toast);

    expect(apiMock.printEscpos).toHaveBeenCalledWith(5, "EPSON TM-T20");
    expect(window.print).not.toHaveBeenCalled();
    expect(apiMock.recordPrint).not.toHaveBeenCalled();
    expect(toast).not.toHaveBeenCalled();
  });

  it("si el ticket salió pero no se pudo anotar (null) no reabre el diálogo", async () => {
    installPrint(() => {});
    apiMock.printEscpos.mockResolvedValue(null);
    const toast = vi.fn();

    await printSale(6, "TM-T20", toast);

    expect(apiMock.printEscpos).toHaveBeenCalledWith(6, "TM-T20");
    expect(window.print).not.toHaveBeenCalled();
    expect(apiMock.recordPrint).not.toHaveBeenCalled();
    expect(toast).not.toHaveBeenCalled();
  });

  it("si el ESC/POS falla cae al diálogo del sistema", async () => {
    installPrint(() => {});
    apiMock.printEscpos.mockRejectedValue(new Error("puerto ocupado"));
    const toast = vi.fn();

    await printSale(11, "TM-T20", toast);

    expect(apiMock.printEscpos).toHaveBeenCalledWith(11, "TM-T20");
    expect(toast).toHaveBeenCalledWith(
      expect.stringContaining("No se pudo imprimir en «TM-T20»"),
      "err",
    );
    expect(window.print).toHaveBeenCalledTimes(1);
    expect(apiMock.recordPrint).toHaveBeenCalledWith(11, null);
  });
});
