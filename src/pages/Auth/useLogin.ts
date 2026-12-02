import { FormEvent, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText } from "../../lib";

export function useLogin() {
  const { signedIn } = useApp();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await signedIn(await api.login(username, password));
    } catch (err) {
      setError(errText(err));
      setPassword("");
    } finally {
      setBusy(false);
    }
  };

  return { username, setUsername, password, setPassword, error, busy, submit };
}

export type LoginModel = ReturnType<typeof useLogin>;
