import { FormEvent, useCallback, useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText } from "../../lib";
import type { PrinterInfo, Settings } from "../../types";

export function useSettings() {
  const { settings, reloadSettings, toast } = useApp();
  const [form, setForm] = useState<Settings>(settings);
  const [printers, setPrinters] = useState<PrinterInfo[]>([]);
  const [loadingPrinters, setLoadingPrinters] = useState(false);

  useEffect(() => setForm(settings), [settings]);

  const set = (key: string, value: string) => setForm((f) => ({ ...f, [key]: value }));

  const refreshPrinters = useCallback(
    async (autoSelect = false) => {
      setLoadingPrinters(true);
      try {
        const list = await api.listPrinters();
        setPrinters(list);
        if (!autoSelect) return;
        setForm((current) => {
          const saved = (current.printer_name ?? "").trim();
          if (saved && list.some((p) => p.name === saved)) return current;
          if (saved && !list.some((p) => p.name === saved) && list.length === 0) return current;
          // Auto-selección segura: solo 1 impresora, o la predeterminada de Windows.
          if (!saved && list.length === 1) {
            return { ...current, printer_name: list[0].name };
          }
          if (!saved) {
            const def = list.find((p) => p.isDefault);
            if (def) return { ...current, printer_name: def.name };
          }
          return current;
        });
      } catch (err) {
        // No bloquear los ajustes si la detección falla (p. ej. fuera de Windows).
        toast(`No se pudieron detectar impresoras: ${errText(err)}`, "err");
      } finally {
        setLoadingPrinters(false);
      }
    },
    [toast],
  );

  useEffect(() => {
    void refreshPrinters(true);
  }, [refreshPrinters]);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try {
      await api.saveSettings(form);
      await reloadSettings();
      toast("Ajustes guardados");
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  return { form, set, submit, printers, loadingPrinters, refreshPrinters };
}

export type SettingsModel = ReturnType<typeof useSettings>;
