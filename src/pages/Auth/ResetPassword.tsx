import { Field, FormActions } from "../../components";
import { useResetAdmin } from "./useResetAdmin";

export default function ResetPassword({
  onCancel,
  onDone,
}: {
  onCancel: () => void;
  onDone: (username: string) => void;
}) {
  const model = useResetAdmin(onDone);

  return (
    <div className="auth">
      <form className="panel auth-card form-col" onSubmit={model.submit}>
        <h2>Restablecer administrador</h2>
        <p className="muted">
          Recupera el acceso cuando el dueño olvidó su contraseña. Solo funciona con un administrador activo y sin
          sesión abierta. La acción queda registrada en la bitácora.
        </p>
        <Field label="Usuario administrador">
          <input
            className="input"
            autoFocus
            autoComplete="username"
            value={model.username}
            onChange={(e) => model.setUsername(e.target.value)}
          />
        </Field>
        <Field label="Nueva contraseña" hint="Mínimo 8 caracteres">
          <input
            className="input"
            type="password"
            autoComplete="new-password"
            value={model.password}
            onChange={(e) => model.setPassword(e.target.value)}
          />
        </Field>
        <Field label="Repite la nueva contraseña">
          <input
            className="input"
            type="password"
            autoComplete="new-password"
            value={model.repeat}
            onChange={(e) => model.setRepeat(e.target.value)}
          />
        </Field>
        <Field label={`Escribe ${model.CONFIRM} para confirmar`}>
          <input
            className="input"
            autoComplete="off"
            value={model.confirm}
            onChange={(e) => model.setConfirm(e.target.value)}
          />
        </Field>
        {model.error && <div className="form-error">{model.error}</div>}
        <FormActions>
          <button type="button" className="btn" onClick={onCancel}>
            Volver
          </button>
          <button
            type="submit"
            className="btn danger"
            disabled={model.busy || !model.username || model.password.length < 8 || !model.confirm}
          >
            {model.busy ? "Restableciendo…" : "Restablecer contraseña"}
          </button>
        </FormActions>
      </form>
    </div>
  );
}
