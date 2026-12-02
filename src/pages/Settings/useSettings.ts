import { FormEvent, useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText } from "../../lib";
import type { Settings } from "../../types";

export function useSettings() {
  const { settings, reloadSettings, toast } = useApp();
  const [form, setForm] = useState<Settings>(settings);

  useEffect(() => setForm(settings), [settings]);

  const set = (key: string, value: string) => setForm((f) => ({ ...f, [key]: value }));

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

  return { form, set, submit };
}

export type SettingsModel = ReturnType<typeof useSettings>;
