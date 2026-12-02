import { useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText, today } from "../../lib";
import type { ImportReport } from "../../types";

export function useProfile() {
  const { toast } = useApp();
  const [report, setReport] = useState<ImportReport | null>(null);

  const exportProfile = async () => {
    try {
      const path = await save({
        defaultPath: `perfil-negocio-${today()}.json`,
        filters: [{ name: "Perfil del negocio", extensions: ["json"] }],
      });
      if (!path) return;
      await api.exportProfileTo(path);
      toast("Perfil exportado");
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  const importProfile = async () => {
    try {
      const path = await open({ multiple: false, filters: [{ name: "Perfil del negocio", extensions: ["json"] }] });
      if (!path || Array.isArray(path)) return;
      setReport(await api.importProfileFrom(path));
      toast("Perfil importado");
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  return { report, exportProfile, importProfile };
}

export type ProfileModel = ReturnType<typeof useProfile>;
