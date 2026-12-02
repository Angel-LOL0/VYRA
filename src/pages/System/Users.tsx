import { Checkbox, DataTable, Field, FormActions, Modal } from "../../components";
import type { Column } from "../../components";
import { ROLE_LABEL } from "../../lib";
import type { User } from "../../types";
import { useUsers } from "./useUsers";
import type { UsersModel } from "./useUsers";

function UserForm({ model }: { model: UsersModel }) {
  if (!model.form) return null;
  const form = model.form;
  return (
    <Modal title={form.id ? "Editar usuario" : "Nuevo usuario"} onClose={model.closeForm}>
      <form className="form-col" onSubmit={model.submit}>
        <Field label="Usuario">
          <input className="input" required autoFocus value={form.username} onChange={(e) => model.set("username", e.target.value)} />
        </Field>
        <Field label="Nombre">
          <input className="input" required value={form.displayName} onChange={(e) => model.set("displayName", e.target.value)} />
        </Field>
        <Field label="Rol">
          <select className="input" value={form.role} onChange={(e) => model.set("role", e.target.value as "admin" | "cashier")}>
            <option value="cashier">Cajero (vende, abre/cierra su caja)</option>
            <option value="admin">Administrador (acceso total)</option>
          </select>
        </Field>
        <Field label={form.id ? "Contraseña nueva (vacío = no cambiar)" : "Contraseña"} hint="Mínimo 8 caracteres">
          <input
            className="input"
            type="password"
            required={!form.id}
            value={form.password}
            onChange={(e) => model.set("password", e.target.value)}
          />
        </Field>
        <Checkbox label="Activo" checked={form.active} onChange={(v) => model.set("active", v)} />
        <FormActions>
          <button type="button" className="btn" onClick={model.closeForm}>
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

const columns = (model: UsersModel): Column<User>[] => [
  {
    key: "username",
    header: "Usuario",
    render: (u) => (
      <>
        {u.username} {u.id === model.me?.id && <small className="muted">(tú)</small>}
      </>
    ),
  },
  { key: "name", header: "Nombre", render: (u) => u.displayName },
  { key: "role", header: "Rol", render: (u) => ROLE_LABEL[u.role] },
  { key: "active", header: "Estado", render: (u) => (u.active ? "Activo" : "Desactivado") },
  {
    key: "actions",
    header: "",
    className: "actions",
    render: (u) => (
      <button className="btn small" onClick={() => model.openEdit(u)}>
        Editar
      </button>
    ),
  },
];

export default function Users() {
  const model = useUsers();

  return (
    <>
      <div className="toolbar">
        <button className="btn primary" onClick={model.openNew}>
          + Nuevo usuario
        </button>
      </div>
      <DataTable columns={columns(model)} rows={model.users} rowKey={(u) => u.id} empty="Sin usuarios" rowClass={(u) => (u.active ? undefined : "inactive")} />
      <UserForm model={model} />
    </>
  );
}
