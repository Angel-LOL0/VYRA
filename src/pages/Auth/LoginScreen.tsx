import { useState } from "react";
import { Field } from "../../components";
import { useLogin } from "./useLogin";
import ResetPassword from "./ResetPassword";

export default function LoginScreen() {
  const model = useLogin();
  const [resetting, setResetting] = useState(false);
  const [notice, setNotice] = useState("");

  if (resetting) {
    return (
      <ResetPassword
        onCancel={() => setResetting(false)}
        onDone={(username) => {
          model.setUsername(username);
          setResetting(false);
          setNotice("Contraseña restablecida. Inicia sesión con la nueva.");
        }}
      />
    );
  }

  return (
    <div className="auth">
      <form className="panel auth-card form-col" onSubmit={model.submit}>
        <h2>Punto de venta</h2>
        <p className="muted">Inicia sesión para continuar</p>
        {notice && <div className="banner okbox">{notice}</div>}
        <Field label="Usuario">
          <input
            className="input"
            autoFocus
            autoComplete="username"
            value={model.username}
            onChange={(e) => model.setUsername(e.target.value)}
          />
        </Field>
        <Field label="Contraseña">
          <input
            className="input"
            type="password"
            autoComplete="current-password"
            value={model.password}
            onChange={(e) => model.setPassword(e.target.value)}
          />
        </Field>
        {model.error && <div className="form-error">{model.error}</div>}
        <button className="btn primary big" type="submit" disabled={model.busy || !model.username || !model.password}>
          {model.busy ? "Entrando…" : "Entrar"}
        </button>
        <button
          type="button"
          className="btn ghost"
          onClick={() => {
            setNotice("");
            setResetting(true);
          }}
        >
          ¿Olvidaste la contraseña?
        </button>
      </form>
    </div>
  );
}
