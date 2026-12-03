import { act, renderHook } from "@testing-library/react";
import type { FormEvent } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", () => ({
  api: { resetAdminPassword: vi.fn() },
}));

import { api } from "../../api";
import { useResetAdmin } from "./useResetAdmin";

const apiMock = vi.mocked(api);
const submitEvent = () => ({ preventDefault: vi.fn() }) as unknown as FormEvent;

function render(onDone: () => void) {
  const { result } = renderHook(() => useResetAdmin(onDone));
  const set = (key: "username" | "password" | "repeat" | "confirm", value: string) => {
    act(() => {
      if (key === "username") result.current.setUsername(value);
      if (key === "password") result.current.setPassword(value);
      if (key === "repeat") result.current.setRepeat(value);
      if (key === "confirm") result.current.setConfirm(value);
    });
  };
  return { result, set };
}

beforeEach(() => {
  vi.clearAllMocks();
  apiMock.resetAdminPassword.mockResolvedValue(undefined);
});

describe("useResetAdmin", () => {
  it("envía usuario, contraseña y frase, y avisa al terminar", async () => {
    const onDone = vi.fn();
    const { result, set } = render(onDone);
    set("username", " admin ");
    set("password", "nueva-clave-1");
    set("repeat", "nueva-clave-1");
    set("confirm", "RESTABLECER");

    await act(async () => {
      await result.current.submit(submitEvent());
    });

    expect(apiMock.resetAdminPassword).toHaveBeenCalledWith("admin", "nueva-clave-1", "RESTABLECER");
    expect(onDone).toHaveBeenCalledWith("admin");
    expect(result.current.error).toBe("");
    expect(result.current.busy).toBe(false);
  });

  it("acepta la frase en minúsculas", async () => {
    const onDone = vi.fn();
    const { result, set } = render(onDone);
    set("password", "nueva-clave-1");
    set("repeat", "nueva-clave-1");
    set("confirm", "restablecer");

    await act(async () => {
      await result.current.submit(submitEvent());
    });

    expect(apiMock.resetAdminPassword).toHaveBeenCalledWith("admin", "nueva-clave-1", "restablecer");
    expect(onDone).toHaveBeenCalledWith("admin");
  });

  it("no llama al núcleo si las contraseñas no coinciden", async () => {
    const onDone = vi.fn();
    const { result, set } = render(onDone);
    set("password", "nueva-clave-1");
    set("repeat", "otra-clave-1");
    set("confirm", "RESTABLECER");

    await act(async () => {
      await result.current.submit(submitEvent());
    });

    expect(apiMock.resetAdminPassword).not.toHaveBeenCalled();
    expect(onDone).not.toHaveBeenCalled();
    expect(result.current.error).toBe("Las contraseñas no coinciden");
  });

  it("no llama al núcleo con una contraseña corta", async () => {
    const onDone = vi.fn();
    const { result, set } = render(onDone);
    set("password", "corta");
    set("repeat", "corta");
    set("confirm", "RESTABLECER");

    await act(async () => {
      await result.current.submit(submitEvent());
    });

    expect(apiMock.resetAdminPassword).not.toHaveBeenCalled();
    expect(result.current.error).toContain("al menos 8");
  });

  it("no llama al núcleo sin la frase de confirmación", async () => {
    const onDone = vi.fn();
    const { result, set } = render(onDone);
    set("password", "nueva-clave-1");
    set("repeat", "nueva-clave-1");
    set("confirm", "CONFIRMAR");

    await act(async () => {
      await result.current.submit(submitEvent());
    });

    expect(apiMock.resetAdminPassword).not.toHaveBeenCalled();
    expect(result.current.error).toContain("RESTABLECER");
  });

  it("muestra el error del núcleo y no avisa que terminó", async () => {
    apiMock.resetAdminPassword.mockRejectedValue("Ese usuario no es un administrador activo");
    const onDone = vi.fn();
    const { result, set } = render(onDone);
    set("password", "nueva-clave-1");
    set("repeat", "nueva-clave-1");
    set("confirm", "RESTABLECER");

    await act(async () => {
      await result.current.submit(submitEvent());
    });

    expect(result.current.error).toBe("Ese usuario no es un administrador activo");
    expect(result.current.busy).toBe(false);
    expect(onDone).not.toHaveBeenCalled();
  });
});
