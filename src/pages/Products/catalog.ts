import type { CatalogImportPreview, CatalogImportReport } from "../../types";

/** Filtros de archivo que entiende el núcleo (CSV o libro de Excel/Calc). */
export const CATALOG_FILTERS = [
  { name: "Inventario (CSV o Excel)", extensions: ["csv", "xlsx", "xlsm", "xls", "ods"] },
];

export const CATALOG_EXPORT_FILTERS = [{ name: "Excel", extensions: ["xlsx"] }];
export const CATALOG_CSV_FILTERS = [{ name: "CSV", extensions: ["csv"] }];

export function formatLabel(format: string): string {
  return format === "excel" ? "Excel" : "CSV";
}

/** Texto corto para el encabezado del modal de vista previa. */
export function previewSummary(preview: CatalogImportPreview): string {
  const rows = `${preview.totalRows} ${preview.totalRows === 1 ? "fila" : "filas"}`;
  return `${formatLabel(preview.format)} · ${rows} · ${preview.productsAdded} nuevo(s) · ${preview.productsUpdated} actualizado(s)`;
}

/**
 * Motivo por el que no se puede importar, o `null` si la vista previa está lista.
 * Se usa para desactivar el botón y explicar por qué.
 */
export function importBlockedReason(preview: CatalogImportPreview | null): string | null {
  if (!preview) return "Elige un archivo para ver la vista previa.";
  if (preview.errorsTotal > 0) {
    return `Corrige ${preview.errorsTotal} ${preview.errorsTotal === 1 ? "fila" : "filas"} con errores antes de importar.`;
  }
  if (preview.totalRows === 0) return "El archivo no tiene filas de productos.";
  if (preview.productsAdded + preview.productsUpdated === 0) return "No hay productos para importar.";
  return null;
}

/** Resumen en español de lo que realmente se aplicó. */
export function importSummary(report: CatalogImportReport): string {
  const parts: string[] = [];
  if (report.productsAdded > 0) parts.push(`${report.productsAdded} nuevo(s)`);
  if (report.productsUpdated > 0) parts.push(`${report.productsUpdated} actualizado(s)`);
  if (report.categoriesAdded > 0) parts.push(`${report.categoriesAdded} categoría(s)`);
  if (report.stockUpdated > 0) parts.push(`${report.stockUpdated} existencia(s) ajustada(s)`);
  return parts.length > 0 ? `Importado: ${parts.join(", ")}.` : "No había cambios que aplicar.";
}
