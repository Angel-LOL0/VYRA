import { api } from "../api";
import { errText } from "./errors";

/**
 * Imprime el ticket con el diálogo del sistema y registra el resultado.
 * Un error de impresión se avisa y se anota, pero NUNCA toca la venta (ya está confirmada).
 */
export async function printSale(saleId: number, toast: (msg: string, kind?: "ok" | "err") => void) {
  let error: string | null = null;
  try {
    window.print();
  } catch (e) {
    error = errText(e);
    toast(`No se pudo imprimir (${error}). La venta quedó registrada sin cambios; puedes reintentar.`, "err");
  }
  try {
    await api.recordPrint(saleId, error);
  } catch {
    /* anotar el intento es secundario */
  }
}
