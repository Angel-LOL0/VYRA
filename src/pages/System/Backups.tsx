import type { Column } from "../../components";
import { DataTable } from "../../components";
import type { BackupFile } from "../../types";
import type { BackupsModel } from "./useBackups";
import { useBackups } from "./useBackups";

const columns = (model: BackupsModel): Column<BackupFile>[] => [
  { key: "name", header: "Archivo", render: (f) => f.name },
  {
    key: "size",
    header: "Tamaño",
    className: "num muted",
    headerClassName: "num",
    render: (f) => model.kb(f.size),
  },
  {
    key: "actions",
    header: "",
    className: "actions",
    render: (f) => (
      <button
        className="btn small danger"
        onClick={() => model.restore(f.path)}
      >
        Restaurar
      </button>
    ),
  },
];

export default function Backups() {
  const model = useBackups();

  return (
    <>
      <div className="toolbar">
        <button className="btn primary" onClick={model.create}>
          Crear respaldo…
        </button>
        <button className="btn" onClick={model.restoreFromFile}>
          Restaurar desde archivo…
        </button>
      </div>
      <p className="muted">
        Al cerrar cada caja se guarda un respaldo automático (se conservan los
        últimos 14). Para llevar tu negocio a otra computadora: crea un
        respaldo, cópielo y restáuralo desde la pantalla inicial de la nueva
        instalación.
      </p>
      <DataTable
        title="Respaldos automáticos y de seguridad"
        columns={columns(model)}
        rows={model.files}
        rowKey={(f) => f.path}
        empty="Todavía no hay respaldos automáticos (se crean al cerrar la caja)."
      />
    </>
  );
}
