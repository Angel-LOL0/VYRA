/** Convierte cualquier valor lanzado en un mensaje legible para el usuario. */
export const errText = (e: unknown) =>
  typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
