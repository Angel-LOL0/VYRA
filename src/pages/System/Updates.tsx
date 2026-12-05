import { Field } from "../../components";
import type { UpdateMode } from "../../lib/updater";
import { useUpdates } from "./useUpdates";

const MODES: { value: UpdateMode; label: string; hint: string }[] = [
  {
    value: "off",
    label: "Desactivadas (100 % local)",
    hint: "Opción por defecto. El programa no consulta Internet ni busca actualizaciones.",
  },
  {
    value: "check",
    label: "Avisar cuando haya una actualización",
    hint: "Al iniciar se consulta si hay una versión nueva. Solo se avisa; tú decides si la instalas.",
  },
  {
    value: "auto",
    label: "Descargar e instalar automáticamente",
    hint: "Al iniciar se descarga e instala la versión nueva y la app se reinicia. Se ejecuta antes de empezar a vender.",
  },
];

export default function Updates() {
  const model = useUpdates();
  const pct =
    model.progress?.total && model.progress.total > 0
      ? Math.min(100, Math.round((model.progress.downloaded / model.progress.total) * 100))
      : null;
  const hint = MODES.find((m) => m.value === model.mode)?.hint;

  return (
    <div className="panel form-col narrow">
      <h3>Actualizaciones del programa</h3>
      <p className="muted">
        VYRA funciona sin Internet. Actualizarse es opcional y lo decide cada equipo: mientras esté desactivado, el
        programa no hace ninguna petición de red.
      </p>

      <Field label="Modo de actualización" hint={hint}>
        <select
          className="input"
          value={model.mode}
          onChange={(e) => model.changeMode(e.target.value as UpdateMode)}
          disabled={model.installing}
        >
          {MODES.map((m) => (
            <option key={m.value} value={m.value}>
              {m.label}
            </option>
          ))}
        </select>
      </Field>

      <div className="toolbar">
        <span className="muted">
          Versión instalada: <strong>{model.version}</strong>
        </span>
        <button className="btn" onClick={model.check} disabled={model.checking || model.installing}>
          {model.checking ? "Buscando…" : "Buscar actualizaciones"}
        </button>
      </div>

      {model.update && (
        <div className="banner okbox">
          <strong>VYRA {model.update.version} está disponible.</strong>
          {model.update.date && (
            <div className="muted">Publicada: {new Date(model.update.date).toLocaleDateString()}</div>
          )}
          {model.update.body && <pre className="update-notes">{model.update.body}</pre>}
          <button className="btn primary" onClick={model.install} disabled={model.installing}>
            {model.installing ? "Descargando…" : "Descargar e instalar"}
          </button>
          {model.progress && (
            <div className="update-progress">
              <progress max={100} value={pct ?? undefined} />
              <span className="muted">
                {pct !== null && model.progress.total
                  ? `${pct}% (${Math.round(model.progress.downloaded / 1024)} / ${Math.round(
                      model.progress.total / 1024,
                    )} KB)`
                  : `${Math.round(model.progress.downloaded / 1024)} KB descargados`}
              </span>
            </div>
          )}
        </div>
      )}

      {model.lastCheck && <p className="muted">Última comprobación: {model.lastCheck}</p>}

      <p className="muted">
        Para recibir una actualización, el release debe estar publicado en GitHub (no en borrador y sin la marca de
        «prerelease»), porque el programa lee el manifiesto del último release estable.
      </p>
    </div>
  );
}
