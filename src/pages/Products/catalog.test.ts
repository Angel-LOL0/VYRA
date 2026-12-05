import { describe, expect, it } from "vitest";
import type { CatalogImportPreview, CatalogImportReport } from "../../types";
import { formatLabel, importBlockedReason, importSummary, previewSummary } from "./catalog";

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

describe("catálogo: vista previa e importación", () => {
  it("etiqueta el formato leído", () => {
    expect(formatLabel("csv")).toBe("CSV");
    expect(formatLabel("excel")).toBe("Excel");
  });

  it("resume filas y productos nuevos/actualizados", () => {
    expect(previewSummary(preview())).toBe("CSV · 2 filas · 2 nuevo(s) · 0 actualizado(s)");
  });

  it("permite importar una vista previa sin errores", () => {
    expect(importBlockedReason(preview())).toBeNull();
  });

  it("bloquea la importación cuando hay filas con errores", () => {
    const reason = importBlockedReason(
      preview({ errorsTotal: 1, errors: [{ row: 3, message: "Falta el precio" }] }),
    );
    expect(reason).toContain("1 fila");
  });

  it("bloquea la importación de un archivo sin filas o sin productos", () => {
    expect(importBlockedReason(preview({ totalRows: 0, productsAdded: 0 }))).toContain("no tiene filas");
    expect(importBlockedReason(preview({ productsAdded: 0, productsUpdated: 0 }))).toContain(
      "No hay productos",
    );
    expect(importBlockedReason(null)).toContain("Elige un archivo");
  });

  it("resume los cambios aplicados y el caso sin cambios", () => {
    expect(importSummary(report({ productsAdded: 1, productsUpdated: 2, categoriesAdded: 1, stockUpdated: 3 }))).toBe(
      "Importado: 1 nuevo(s), 2 actualizado(s), 1 categoría(s), 3 existencia(s) ajustada(s).",
    );
    expect(importSummary(report({ productsAdded: 0, productsUpdated: 0 }))).toBe(
      "No había cambios que aplicar.",
    );
  });
});
