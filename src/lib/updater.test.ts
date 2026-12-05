import { beforeEach, describe, expect, it } from "vitest";
import { getUpdateMode, isTauri, setUpdateMode } from "./updater";

describe("preferencia de actualizaciones", () => {
  beforeEach(() => localStorage.clear());

  it("está apagada por defecto (100 % local)", () => {
    expect(getUpdateMode()).toBe("off");
  });

  it("guarda y recupera el modo elegido", () => {
    setUpdateMode("check");
    expect(getUpdateMode()).toBe("check");
    setUpdateMode("auto");
    expect(getUpdateMode()).toBe("auto");
  });

  it("ignora valores desconocidos y vuelve a apagado", () => {
    localStorage.setItem("vyra.updates.mode", "on");
    expect(getUpdateMode()).toBe("off");
  });

  it("fuera de Tauri no se consulta la red", () => {
    expect(isTauri()).toBe(false);
  });
});
