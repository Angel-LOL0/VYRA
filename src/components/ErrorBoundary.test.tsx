import { fireEvent, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ErrorBoundary } from "./ErrorBoundary";

function Boom(): ReactElement {
  throw new Error("fallo de prueba");
}

describe("ErrorBoundary", () => {
  beforeEach(() => {
    vi.spyOn(console, "error").mockImplementation(() => {});
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("muestra la pantalla de recuperación en lugar de dejar la ventana en blanco", () => {
    render(
      <ErrorBoundary>
        <Boom />
      </ErrorBoundary>,
    );

    expect(screen.getByRole("alert")).toBeTruthy();
    expect(screen.getByText("Algo salió mal")).toBeTruthy();
    expect(screen.getByText("fallo de prueba")).toBeTruthy();
  });

  it("reintenta y vuelve a mostrar el contenido cuando el error fue transitorio", () => {
    let shouldThrow = true;
    function Flaky() {
      if (shouldThrow) throw new Error("transitorio");
      return <p>contenido recuperado</p>;
    }

    render(
      <ErrorBoundary>
        <Flaky />
      </ErrorBoundary>,
    );

    shouldThrow = false;
    fireEvent.click(screen.getByRole("button", { name: "Reintentar" }));

    expect(screen.getByText("contenido recuperado")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
