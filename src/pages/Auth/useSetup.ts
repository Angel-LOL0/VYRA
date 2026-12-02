import { FormEvent, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText } from "../../lib";

export function useSetup() {
  const { signedIn, boot, toast } = useApp();
  const [displayName, setDisplayName] = useState("");
  const [username, setUsername] = useState("admin");
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (password !== repeat) {
      setError("Las contraseñas no coinciden");
      return;
    }
    setBusy(true);
    setError("");
    try {
      await signedIn(await api.setupFirstAdmin(username, displayName, password));
    } catch (err) {
      setError(errText(err));
    } finally {
      setBusy(false);
    }
  };

  // Otra instalación: traer todos los datos desde un respaldo
  const restore = async () => {
    const path = await open({ multiple: false, filters: [{ name: "Respaldo de VYRA", extensions: ["db"] }] });
    if (typeof path !== "string") return;
    try {
      await api.restoreBackup(path);
      toast("Respaldo restaurado. Inicia sesión con tu usuario de siempre.");
      await boot();
    } catch (err) {
      setError(errText(err));
    }
  };

  return {
    displayName,
    setDisplayName,
    username,
    setUsername,
    password,
    setPassword,
    repeat,
    setRepeat,
    error,
    busy,
    submit,
    restore,
  };
}

export type SetupModel = ReturnType<typeof useSetup>;
