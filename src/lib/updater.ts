import type { Update } from "@tauri-apps/plugin-updater";

/**
 * Preferencia LOCAL de actualizaciones (vive en el navegador embebido, no en la
 * base de datos): es una decisión de cada equipo, no del negocio.
 *
 * - `off`   → nunca se comprueba nada. Comportamiento 100 % offline (por defecto).
 * - `check` → al iniciar se consulta si hay una versión nueva y solo se avisa.
 * - `auto`  → al iniciar se consulta, descarga e instala (la app se reinicia).
 */
export type UpdateMode = "off" | "check" | "auto";

const MODE_KEY = "vyra.updates.mode";

export function getUpdateMode(): UpdateMode {
  try {
    const value = localStorage.getItem(MODE_KEY);
    return value === "check" || value === "auto" ? value : "off";
  } catch {
    return "off";
  }
}

export function setUpdateMode(mode: UpdateMode): void {
  try {
    localStorage.setItem(MODE_KEY, mode);
  } catch {
    /* almacenamiento no disponible: el modo queda en memoria hasta reiniciar */
  }
}

/** ¿Estamos dentro de la ventana de Tauri? (en Vitest/jsdom no lo estamos). */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Consulta el manifiesto de actualizaciones. Devuelve `null` si ya es la última. */
export async function checkForUpdates(): Promise<Update | null> {
  if (!isTauri()) return null;
  const { check } = await import("@tauri-apps/plugin-updater");
  return check({ timeout: 20_000 });
}

export interface InstallProgress {
  downloaded: number;
  /** Tamaño total en bytes, si el servidor lo informa. */
  total: number | null;
}

/** Descarga el paquete, lo instala y reinicia la app con la versión nueva. */
export async function installUpdate(
  update: Update,
  onProgress?: (progress: InstallProgress) => void,
): Promise<void> {
  const { relaunch } = await import("@tauri-apps/plugin-process");

  let downloaded = 0;
  let total: number | null = null;

  await update.downloadAndInstall(
    (event) => {
      if (event.event === "Started") {
        total = event.data.contentLength ?? null;
      } else if (event.event === "Progress") {
        downloaded += event.data.chunkLength;
      }
      onProgress?.({ downloaded, total });
    },
    // En Windows el instalador reinicia la app; en macOS/Linux el `relaunch`
    // de abajo arranca la versión recién instalada.
    { timeout: 5 * 60_000, restartAfterInstall: true },
  );

  await relaunch();
}

/** Versión que está ejecutándose actualmente (p. ej. "0.1.0"). */
export async function installedVersion(): Promise<string> {
  if (!isTauri()) return "—";
  const { getVersion } = await import("@tauri-apps/api/app");
  return getVersion();
}
