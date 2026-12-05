import { useCallback, useEffect, useRef, useState } from "react";
import type { Update } from "@tauri-apps/plugin-updater";
import { useApp } from "../../context";
import { errText } from "../../lib";
import {
  checkForUpdates,
  getUpdateMode,
  installUpdate,
  installedVersion,
  isTauri,
  setUpdateMode as persistUpdateMode,
} from "../../lib/updater";
import type { InstallProgress, UpdateMode } from "../../lib/updater";

const MODE_TOAST: Record<UpdateMode, string> = {
  off: "Actualizaciones desactivadas: el programa no usará Internet",
  check: "Se avisará cuando haya una actualización disponible",
  auto: "Actualizaciones automáticas activadas (se instalan al iniciar)",
};

export function useUpdates() {
  const { toast } = useApp();
  const [mode, setMode] = useState<UpdateMode>(() => getUpdateMode());
  const [version, setVersion] = useState("…");
  const [update, setUpdate] = useState<Update | null>(null);
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<InstallProgress | null>(null);
  const [lastCheck, setLastCheck] = useState<string | null>(null);
  const updateRef = useRef<Update | null>(null);

  useEffect(() => {
    installedVersion()
      .then(setVersion)
      .catch(() => setVersion("—"));
    return () => {
      // Libera el recurso del backend si el usuario sale sin instalar.
      updateRef.current?.close().catch(() => {});
    };
  }, []);

  const changeMode = (next: UpdateMode) => {
    setMode(next);
    persistUpdateMode(next);
    toast(MODE_TOAST[next]);
  };

  const check = useCallback(async () => {
    if (!isTauri()) {
      toast("Las actualizaciones solo funcionan en la aplicación instalada", "err");
      return null;
    }
    setChecking(true);
    try {
      await updateRef.current?.close().catch(() => {});
      updateRef.current = null;
      setUpdate(null);
      setProgress(null);
      const found = await checkForUpdates();
      updateRef.current = found;
      setUpdate(found);
      setLastCheck(new Date().toLocaleTimeString());
      if (found) {
        toast(`Actualización ${found.version} disponible`);
      } else {
        toast("Ya tienes la última versión");
      }
      return found;
    } catch (e) {
      toast(`No se pudo comprobar: ${errText(e)}`, "err");
      return null;
    } finally {
      setChecking(false);
    }
  }, [toast]);

  const install = useCallback(async () => {
    const current = updateRef.current;
    if (!current || installing) return;
    setInstalling(true);
    setProgress({ downloaded: 0, total: null });
    try {
      toast(`Descargando VYRA ${current.version}…`);
      await installUpdate(current, setProgress);
      toast("Actualización instalada. Reiniciando…");
    } catch (e) {
      toast(`No se pudo instalar: ${errText(e)}`, "err");
      setInstalling(false);
    }
  }, [installing, toast]);

  return { mode, changeMode, version, update, checking, check, installing, progress, install, lastCheck };
}

export type UpdatesModel = ReturnType<typeof useUpdates>;
