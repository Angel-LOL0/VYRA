import { Field } from "../../components";
import { useLogin } from "./useLogin";

export default function LoginScreen() {
  const model = useLogin();

  return (
    <div className="auth">
      <form className="panel auth-card form-col" onSubmit={model.submit}>
        <h2>Punto de venta</h2>
        <p className="muted">Inicia sesión para continuar</p>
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
      </form>
    </div>
  );
}
