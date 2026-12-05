import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CatalogImportPreview, CatalogImportReport } from "../../types";

const { toastMock, openMock, saveMock } = vi.hoisted(() => ({
  toastMock: vi.fn(),
  openMock: vi.fn(),
  saveMock: vi.fn(),
}));

vi.mock("../../context", () => ({
  useApp: () => ({ toast: toastMock }),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: openMock,
  save: saveMock,
}));

vi.mock("../../api", () => ({
  api: {
    previewCatalogImport: vi.fn(),
    importCatalogFrom: vi.fn(),
    exportCatalogTo: vi.fn(),
    writeCatalogTemplate: vi.fn(),
  },
}));

import { api } from "../../api";
import { useCatalogIO } from "./useCatalogIO";

const apiMock = vi.mocked(api);

function preview(partial: Partial<CatalogImportPreview> = {}): CatalogImportPreview {
  return {
    format: "csv",
    headers: ["Nombre", "Precio"],
    ignoredColumns: [],
    totalRows: 2,
    productsAdded: 2,
    productsUpdated: 0,
    errors: [],
    errorsTotal: 0,
    sample: [],
    ...partial,
  };
}

function report(partial: Partial<CatalogImportReport> = {}): CatalogImportReport {
  return {
    rowsRead: 2,
    productsAdded: 2,
    productsUpdated: 0,
    categoriesAdded: 0,
    stockUpdated: 0,
    ...partial,
  };
}

describe("useCatalogIO", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    saveMock.mockResolvedValue(null);
  });

  it("elige un archivo y muestra la vista previa sin escribir nada", async () => {
    openMock.mockResolvedValue("C:\\datos\\inventario.csv");
    apiMock.previewCatalogImport.mockResolvedValue(preview());
    const onImported = vi.fn();
    const { result } = renderHook(() => useCatalogIO(onImported));

    await act(async () => {
      await result.current.pickFile();
    });

    expect(apiMock.previewCatalogImport).toHaveBeenCalledWith("C:\\datos\\inventario.csv");
    expect(result.current.path).toBe("C:\\datos\\inventario.csv");
    expect(result.current.preview?.productsAdded).toBe(2);
    expect(result.current.busy).toBe(false);
    expect(apiMock.importCatalogFrom).not.toHaveBeenCalled();
  });

  it("no hace nada si se cancela el diálogo", async () => {
    openMock.mockResolvedValue(null);
    const { result } = renderHook(() => useCatalogIO(vi.fn()));

    await act(async () => {
      await result.current.pickFile();
    });

    expect(apiMock.previewCatalogImport).not.toHaveBeenCalled();
    expect(result.current.preview).toBeNull();
  });

  it("muestra el error del archivo y deja el modal limpio", async () => {
    openMock.mockResolvedValue("C:\\datos\\roto.xlsx");
    apiMock.previewCatalogImport.mockRejectedValue(new Error("El archivo está dañado"));
    const { result } = renderHook(() => useCatalogIO(vi.fn()));

    await act(async () => {
      await result.current.pickFile();
    });

    expect(toastMock).toHaveBeenCalledWith("El archivo está dañado", "err");
    expect(result.current.path).toBeNull();
    expect(result.current.preview).toBeNull();
  });

  it("importa con la opción de existencias y refresca la lista", async () => {
    openMock.mockResolvedValue("C:\\datos\\inventario.csv");
    apiMock.previewCatalogImport.mockResolvedValue(
      preview({ productsAdded: 1, productsUpdated: 1 }),
    );
    apiMock.importCatalogFrom.mockResolvedValue(
      report({ productsAdded: 1, productsUpdated: 1, stockUpdated: 2 }),
    );
    const onImported = vi.fn();
    const { result } = renderHook(() => useCatalogIO(onImported));

    act(() => result.current.openModal());
    await act(async () => {
      await result.current.pickFile();
    });
    act(() => result.current.setUpdateStock(true));
    await act(async () => {
      await result.current.applyImport();
    });

    expect(apiMock.importCatalogFrom).toHaveBeenCalledWith("C:\\datos\\inventario.csv", true);
    expect(toastMock).toHaveBeenCalledWith(
      "Importado: 1 nuevo(s), 1 actualizado(s), 2 existencia(s) ajustada(s).",
    );
    expect(onImported).toHaveBeenCalledTimes(1);
    expect(result.current.modal).toBe(false);
    expect(result.current.preview).toBeNull();
  });

  it("exporta el catálogo y confirma cuántos productos se escribieron", async () => {
    saveMock.mockResolvedValue("C:\\datos\\inventario.xlsx");
    apiMock.exportCatalogTo.mockResolvedValue(7);
    const { result } = renderHook(() => useCatalogIO(vi.fn()));

    await act(async () => {
      await result.current.exportCatalog("xlsx");
    });

    expect(saveMock).toHaveBeenCalledOnce();
    expect(apiMock.exportCatalogTo).toHaveBeenCalledWith("C:\\datos\\inventario.xlsx");
    expect(toastMock).toHaveBeenCalledWith("7 producto(s) exportados");
  });

  it("guarda la plantilla elegida", async () => {
    saveMock.mockResolvedValue("C:\\datos\\plantilla.csv");
    apiMock.writeCatalogTemplate.mockResolvedValue(undefined);
    const { result } = renderHook(() => useCatalogIO(vi.fn()));

    await act(async () => {
      await result.current.downloadTemplate("csv");
    });

    expect(apiMock.writeCatalogTemplate).toHaveBeenCalledWith("C:\\datos\\plantilla.csv");
    expect(toastMock).toHaveBeenCalledWith("Plantilla guardada");
  });
});
