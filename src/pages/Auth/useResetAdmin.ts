import { FormEvent, useState } from "react";
import { api } from "../../api";
import { errText } from "../../lib";

const CONFIRM = "RESTABLECER";

/**
 * Recuperación del administrador desde la pantalla de acceso.
 * El núcleo vuelve a validar la frase y los permisos; aquí solo se evita
 * un viaje innecesario y se muestra el error en el formulario.
 */
export function useResetAdmin(onDone: (username: string) => void) {
  const [username, setUsername] = useState("admin");
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [confirm, setConfirm] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError("");
    if (password !== repeat) {
      setError("Las contraseñas no coinciden");
      return;
    }
    if (password.length < 8) {
      setError("La contraseña debe tener al menos 8 caracteres");
      return;
    }
    if (confirm.trim().toUpperCase() !== CONFIRM) {
      setError(`Escribe ${CONFIRM} para confirmar`);
      return;
    }
    setBusy(true);
    try {
      await api.resetAdminPassword(username.trim(), password, confirm.trim());
      onDone(username.trim());
    } catch (err) {
      setError(errText(err));
    } finally {
      setBusy(false);
    }
  };

  return {
    username,
    setUsername,
    password,
    setPassword,
    repeat,
    setRepeat,
    confirm,
    setConfirm,
    error,
    busy,
    submit,
    CONFIRM,
  };
}

export type ResetAdminModel = ReturnType<typeof useResetAdmin>;
