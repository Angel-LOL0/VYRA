import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText, today } from "../../lib";
import type { BackupFile } from "../../types";

export function useBackups() {
  const { toast, logout } = useApp();
  const [files, setFiles] = useState<BackupFile[]>([]);

  const load = async () => {
    try {
      setFiles(await api.listBackups());
    } catch (e) {
      toast(errText(e), "err");
    }
  };
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const create = async () => {
    try {
      const path = await save({
        defaultPath: `pos-respaldo-${today()}.db`,
        filters: [{ name: "Respaldo de VYRA", extensions: ["db"] }],
      });
      if (!path) return;
      await api.createBackup(path);
      toast("Respaldo creado y verificado");
      load();
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  const restore = async (path: string) => {
    if (
      !confirm(
        "Restaurar REEMPLAZA todos los datos actuales (usuarios, productos, ventas, cajas) por los del respaldo.\n\n" +
          "Antes se guardará una copia de seguridad de lo actual. ¿Continuar?",
      )
    )
      return;
    try {
      await api.restoreBackup(path);
      toast("Respaldo restaurado. Inicia sesión de nuevo.");
      await logout();
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  const restoreFromFile = async () => {
    try {
      const path = await open({ multiple: false, filters: [{ name: "Respaldo de VYRA", extensions: ["db"] }] });
      if (path && !Array.isArray(path)) await restore(path);
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  const kb = (n: number) => `${(n / 1024).toFixed(0)} KB`;

  return { files, create, restore, restoreFromFile, kb };
}

export type BackupsModel = ReturnType<typeof useBackups>;
