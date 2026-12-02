import { DataTable, Field, FormActions, Modal, Page, PageHeader } from "../../components";
import type { Column } from "../../components";
import type { Customer } from "../../types";
import { useCustomers } from "./useCustomers";
import type { CustomersModel } from "./useCustomers";

function CustomerForm({ model }: { model: CustomersModel }) {
  if (!model.form) return null;
  const form = model.form;
  return (
    <Modal title={form.id ? "Editar cliente" : "Nuevo cliente"} onClose={model.closeForm}>
      <form onSubmit={model.submit} className="form-col">
        <Field label="Nombre *">
          <input className="input" required autoFocus value={form.name} onChange={(e) => model.set("name", e.target.value)} />
        </Field>
        <Field label="Teléfono">
          <input className="input" value={form.phone} onChange={(e) => model.set("phone", e.target.value)} />
        </Field>
        <Field label="Correo">
          <input className="input" type="email" value={form.email} onChange={(e) => model.set("email", e.target.value)} />
        </Field>
        <Field label="Dirección">
          <input className="input" value={form.address} onChange={(e) => model.set("address", e.target.value)} />
        </Field>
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

const columns = (model: CustomersModel): Column<Customer>[] => [
  { key: "name", header: "Nombre", render: (c) => c.name },
  { key: "phone", header: "Teléfono", className: "muted", render: (c) => c.phone ?? "—" },
  { key: "email", header: "Correo", className: "muted", render: (c) => c.email ?? "—" },
  {
    key: "total",
    header: "Compras totales",
    className: "num",
    headerClassName: "num",
    render: (c) => model.money(c.totalSpent),
  },
  {
    key: "actions",
    header: "",
    className: "actions",
    render: (c) => (
      <>
        <button className="btn small" onClick={() => model.openEdit(c)}>
          Editar
        </button>
        {model.isAdmin && (
          <button className="btn small danger" onClick={() => model.remove(c)}>
            Eliminar
          </button>
        )}
      </>
    ),
  },
];

export default function Customers() {
  const model = useCustomers();

  return (
    <Page>
      <PageHeader
        title="Clientes"
        actions={
          <div className="toolbar">
            <input
              className="input"
              placeholder="Buscar por nombre, teléfono o correo…"
              value={model.search}
              onChange={(e) => model.setSearch(e.target.value)}
            />
            <button className="btn primary" onClick={model.openNew}>
              + Nuevo cliente
            </button>
          </div>
        }
      />

      <DataTable columns={columns(model)} rows={model.customers} rowKey={(c) => c.id} empty="No hay clientes registrados." />

      <CustomerForm model={model} />
    </Page>
  );
}
