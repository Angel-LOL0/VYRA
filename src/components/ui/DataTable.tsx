import type { ReactNode } from "react";
import { Empty } from "./Empty";

export interface Column<T> {
  key: string;
  header: ReactNode;
  render: (row: T) => ReactNode;
  /** Clases del <td>, p. ej. "num" o "actions". */
  className?: string;
  /** Clases del <th> (suele coincidir con className para columnas numéricas). */
  headerClassName?: string;
  /** Clases adicionales calculadas por fila, p. ej. resaltar stock bajo. */
  cellClass?: (row: T) => string | undefined;
}

export interface DataTableProps<T> {
  columns: Column<T>[];
  rows: T[];
  rowKey: (row: T, index: number) => string | number;
  rowClass?: (row: T) => string | undefined;
  empty?: string;
  title?: string;
  /** false para reutilizar la tabla dentro de un panel existente. */
  panel?: boolean;
}

/** Tabla genérica con cabecera, filas y estado vacío. */
export function DataTable<T>({ columns, rows, rowKey, rowClass, empty, title, panel = true }: DataTableProps<T>) {
  const content = (
    <>
      {title && <h3>{title}</h3>}
      <table>
        <thead>
          <tr>
            {columns.map((c) => (
              <th key={c.key} className={c.headerClassName}>
                {c.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, i) => (
            <tr key={rowKey(row, i)} className={rowClass?.(row)}>
              {columns.map((c) => (
                <td key={c.key} className={[c.className, c.cellClass?.(row)].filter(Boolean).join(" ") || undefined}>
                  {c.render(row)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      {rows.length === 0 && <Empty text={empty ?? "Sin datos"} />}
    </>
  );

  return panel ? <div className="panel table-wrap">{content}</div> : <div className="table-wrap">{content}</div>;
}
