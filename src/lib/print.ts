import { api } from "../api";
import { errText } from "./errors";

type Toast = (msg: string, kind?: "ok" | "err") => void;

/**
 * Imprime un ticket. Si hay impresora térmica configurada (ajuste `printer_name`),
 * envía ESC/POS directo por el spooler de Windows y solo cae al diálogo del
 * sistema si el envío RAW falla. Sin nombre configurado, usa el diálogo del
 * navegador como antes.
 *
 * Un error de impresión se avisa y se anota, pero NUNCA toca la venta.
 */
export async function printSale(
  saleId: number,
  printerName: string | undefined,
  toast: Toast,
) {
  const name = (printerName ?? "").trim();
  if (name) {
    try {
      await api.printEscpos(saleId, name);
      return;
    } catch (e) {
      const error = errText(e);
      toast(
        `No se pudo imprimir en «${name}» (${error}). Abriendo el diálogo del sistema; la venta no se modificó.`,
        "err",
      );
      // cae al diálogo del sistema como respaldo
    }
  }
  await printViaDialog(saleId, toast);
}

async function printViaDialog(saleId: number, toast: Toast) {
  let error: string | null = null;
  try {
    window.print();
  } catch (e) {
    error = errText(e);
    toast(
      `No se pudo imprimir (${error}). La venta quedó registrada sin cambios; puedes reintentar.`,
      "err",
    );
  }
  try {
    await api.recordPrint(saleId, error);
  } catch {
    /* anotar el intento es secundario */
  }
}
