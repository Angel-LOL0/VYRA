import { Field } from "../../components";
import { useSetup } from "./useSetup";

export default function SetupScreen() {
  const model = useSetup();

  return (
    <div className="auth">
      <form className="panel auth-card form-col" onSubmit={model.submit}>
        <h2>Bienvenido</h2>
        <p className="muted">Crea la cuenta del administrador para empezar.</p>
        <Field label="Tu nombre">
          <input className="input" autoFocus value={model.displayName} onChange={(e) => model.setDisplayName(e.target.value)} />
        </Field>
        <Field label="Usuario">
          <input className="input" value={model.username} onChange={(e) => model.setUsername(e.target.value)} />
        </Field>
        <Field label="Contraseña (mínimo 8 caracteres)">
          <input
            className="input"
            type="password"
            autoComplete="new-password"
            value={model.password}
            onChange={(e) => model.setPassword(e.target.value)}
          />
        </Field>
        <Field label="Repite la contraseña">
          <input
            className="input"
            type="password"
            autoComplete="new-password"
            value={model.repeat}
            onChange={(e) => model.setRepeat(e.target.value)}
          />
        </Field>
        {model.error && <div className="form-error">{model.error}</div>}
        <button className="btn primary big" type="submit" disabled={model.busy || !model.username || model.password.length < 8}>
          Crear administrador
        </button>
        <hr className="sep" />
        <p className="muted">¿Ya usabas VYRA en otra computadora?</p>
        <button type="button" className="btn" onClick={model.restore}>
          Restaurar desde un respaldo…
        </button>
      </form>
    </div>
  );
}
