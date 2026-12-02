import { Field, FormActions, Modal } from "../components";
import { usePasswordModal } from "./usePasswordModal";

export function PasswordModal({ onClose }: { onClose: () => void }) {
  const model = usePasswordModal(onClose);

  return (
    <Modal title="Cambiar contraseña" onClose={onClose}>
      <form className="form-col" onSubmit={model.submit}>
        <Field label="Contraseña actual">
          <input
            className="input"
            type="password"
            required
            autoFocus
            value={model.oldP}
            onChange={(e) => model.setOldP(e.target.value)}
          />
        </Field>
        <Field label="Contraseña nueva" hint="Mínimo 8 caracteres">
          <input className="input" type="password" required value={model.newP} onChange={(e) => model.setNewP(e.target.value)} />
        </Field>
        <FormActions>
          <button type="button" className="btn" onClick={onClose}>
            Cancelar
          </button>
          <button type="submit" className="btn primary">
            Guardar
          </button>
        </FormActions>
      </form>
    </Modal>
  );
}
