import { useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText, today } from "../../lib";
import type { CatalogImportPreview } from "../../types";
import {
  CATALOG_CSV_FILTERS,
  CATALOG_EXPORT_FILTERS,
  CATALOG_FILTERS,
  importSummary,
} from "./catalog";

export type CatalogKind = "xlsx" | "csv";

/**
 * Flujo de importar/exportar inventario para la página Productos.
 * - Importar siempre pasa por una vista previa (dry-run) antes de escribir.
 * - Exportar y plantilla abren el diálogo «Guardar como».
 * - `onImported` recarga la lista de productos tras una importación real.
 */
export function useCatalogIO(onImported: () => void) {
  const { toast } = useApp();
  const [modal, setModal] = useState(false);
  const [path, setPath] = useState<string | null>(null);
  const [preview, setPreview] = useState<CatalogImportPreview | null>(null);
  const [updateStock, setUpdateStock] = useState(false);
  const [busy, setBusy] = useState(false);

  const reset = () => {
    setPath(null);
    setPreview(null);
    setUpdateStock(false);
  };

  const openModal = () => {
    reset();
    setModal(true);
  };

  const close = () => {
    if (busy) return;
    setModal(false);
    reset();
  };

  const pickFile = async () => {
    try {
      const picked = await open({ multiple: false, filters: CATALOG_FILTERS });
      if (!picked || Array.isArray(picked)) return;
      setBusy(true);
      const result = await api.previewCatalogImport(picked);
      setPath(picked);
      setPreview(result);
    } catch (e) {
      reset();
      toast(errText(e), "err");
    } finally {
      setBusy(false);
    }
  };

  const applyImport = async () => {
    if (!path || !preview || busy) return;
    setBusy(true);
    try {
      const report = await api.importCatalogFrom(path, updateStock);
      toast(importSummary(report));
      setModal(false);
      reset();
      onImported();
    } catch (e) {
      toast(errText(e), "err");
    } finally {
      setBusy(false);
    }
  };

  const exportCatalog = async (kind: CatalogKind) => {
    try {
      const target = await save({
        defaultPath: `inventario-${today()}.${kind}`,
        filters: kind === "xlsx" ? CATALOG_EXPORT_FILTERS : CATALOG_CSV_FILTERS,
      });
      if (!target) return;
      setBusy(true);
      const count = await api.exportCatalogTo(target);
      toast(`${count} producto(s) exportados`);
    } catch (e) {
      toast(errText(e), "err");
    } finally {
      setBusy(false);
    }
  };

  const downloadTemplate = async (kind: CatalogKind) => {
    try {
      const target = await save({
        defaultPath: `plantilla-inventario.${kind}`,
        filters: kind === "xlsx" ? CATALOG_EXPORT_FILTERS : CATALOG_CSV_FILTERS,
      });
      if (!target) return;
      setBusy(true);
      await api.writeCatalogTemplate(target);
      toast("Plantilla guardada");
    } catch (e) {
      toast(errText(e), "err");
    } finally {
      setBusy(false);
    }
  };

  return {
    modal,
    openModal,
    close,
    path,
    preview,
    updateStock,
    setUpdateStock,
    busy,
    pickFile,
    applyImport,
    exportCatalog,
    downloadTemplate,
  };
}

export type CatalogIOModel = ReturnType<typeof useCatalogIO>;
