import { act, renderHook, waitFor } from "@testing-library/react";
import type { KeyboardEvent } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CashSession, Product, SaleDetail } from "../../types";

const { toastMock } = vi.hoisted(() => ({ toastMock: vi.fn() }));

vi.mock("../../context", () => ({
  useApp: () => ({ money: (n: number) => String(n), toast: toastMock }),
}));

vi.mock("../../api", () => ({
  api: {
    listProducts: vi.fn(),
    listCategories: vi.fn(),
    listCustomers: vi.fn(),
    getCashSession: vi.fn(),
    getProductByCode: vi.fn(),
    createSale: vi.fn(),
  },
}));

import { api } from "../../api";
import { useSales } from "./useSales";

const apiMock = vi.mocked(api);

const product = ({ id, ...over }: Partial<Product> & { id: number }): Product => ({
  id,
  sku: null,
  barcode: null,
  name: `Producto ${id}`,
  categoryId: 1,
  categoryName: "Bebidas",
  price: 1000,
  cost: 500,
  stock: 10,
  minStock: 0,
  taxRate: 0,
  trackStock: true,
  active: true,
  saleUnit: "pz",
  wholesalePrice: 0,
  ...over,
});

const CAFE = product({ id: 1, name: "Café", price: 2599, stock: 3 });
const AGOTADO = product({ id: 2, name: "Agotado", sku: "SKU-AGOTADO", price: 500, stock: 0 });
const SERVICIO = product({ id: 3, name: "Servicio", categoryId: 2, price: 700, stock: 0, trackStock: false });

const session = (over: Partial<CashSession> = {}): CashSession => ({
  id: 9,
  openedAt: "2026-12-02T08:00:00",
  closedAt: null,
  openedBy: 1,
  openedByName: "Ana",
  openingAmount: 0,
  closingAmount: null,
  expectedAmount: null,
  difference: null,
  status: "open",
  note: null,
  ...over,
});

const detail = (over: Partial<SaleDetail> = {}): SaleDetail => ({
  id: 1,
  folio: "V-1",
  customerId: null,
  customerName: null,
  userId: 1,
  cashier: "Ana",
  subtotal: 0,
  discount: 0,
  tax: 0,
  total: 0,
  paymentMethod: "cash",
  amountPaid: 0,
  changeAmount: 0,
  status: "completed",
  createdAt: "2026-12-02T10:00:00",
  note: null,
  items: [],
  payments: [],
  replayed: false,
  ...over,
});

const enter = () => ({ key: "Enter" }) as KeyboardEvent<HTMLInputElement>;

beforeEach(() => {
  vi.clearAllMocks();
  toastMock.mockReset();
  apiMock.listProducts.mockResolvedValue([CAFE, AGOTADO, SERVICIO]);
  apiMock.listCategories.mockResolvedValue([
    { id: 1, name: "Bebidas" },
    { id: 2, name: "Servicios" },
  ]);
  apiMock.listCustomers.mockResolvedValue([]);
  apiMock.getCashSession.mockResolvedValue(session());
  apiMock.getProductByCode.mockResolvedValue(null);
  apiMock.createSale.mockResolvedValue(detail());
});

const renderSales = async () => {
  const view = renderHook(() => useSales());
  await waitFor(() => expect(view.result.current.products).toHaveLength(3));
  return view;
};

describe("useSales · carrito y totales", () => {
  it("agrupa el mismo producto en una línea y suma en centavos", async () => {
    const { result } = await renderSales();

    act(() => result.current.addProduct(CAFE));
    act(() => result.current.addProduct(CAFE));

    expect(result.current.cart).toHaveLength(1);
    expect(result.current.cart[0].quantity).toBe(2);
    expect(result.current.cart[0].unitPrice).toBe(2599);
    expect(result.current.total).toBe(5198);
  });

  it("aplica el descuento y lo limita al total", async () => {
    const { result } = await renderSales();
    act(() => result.current.addProduct(CAFE));

    act(() => result.current.changeDiscount("5.98"));
    expect(result.current.total).toBe(2001);

    act(() => result.current.changeDiscount("999"));
    expect(result.current.total).toBe(0);
    expect(result.current.change).toBe(0);
  });

  it("calcula el cambio con lo recibido y lo deja en 0 si falta dinero", async () => {
    const { result } = await renderSales();
    act(() => result.current.addProduct(CAFE));

    act(() => result.current.setPaid("100"));
    expect(result.current.change).toBe(7401);

    act(() => result.current.setPaid("10"));
    expect(result.current.change).toBe(0);
  });

  it("respeta las existencias al agregar y al fijar cantidad", async () => {
    const { result } = await renderSales();

    act(() => result.current.addProduct(AGOTADO));
    expect(result.current.cart).toHaveLength(0);
    expect(toastMock).toHaveBeenCalledWith(expect.stringContaining("Sin existencias"), "err");

    toastMock.mockClear();
    act(() => result.current.addProduct(CAFE));
    act(() => result.current.addProduct(CAFE));
    act(() => result.current.addProduct(CAFE));
    act(() => result.current.addProduct(CAFE));
    expect(result.current.cart[0].quantity).toBe(3);
    expect(toastMock).toHaveBeenCalledTimes(1);

    toastMock.mockClear();
    act(() => result.current.setQty(CAFE.id, 99));
    expect(result.current.cart[0].quantity).toBe(3);
    expect(toastMock).toHaveBeenCalledWith(expect.stringContaining("Solo hay 3"), "err");
  });

  it("permite agregar productos sin control de inventario", async () => {
    const { result } = await renderSales();

    act(() => result.current.addProduct(SERVICIO));

    expect(result.current.cart).toHaveLength(1);
    expect(result.current.cart[0].quantity).toBe(1);
    expect(toastMock).not.toHaveBeenCalled();
  });

  it("elimina la línea al fijar cantidad 0 o al quitarla", async () => {
    const { result } = await renderSales();
    act(() => result.current.addProduct(CAFE));
    act(() => result.current.addProduct(SERVICIO));

    act(() => result.current.setQty(CAFE.id, 0));
    expect(result.current.cart.map((l) => l.product.id)).toEqual([SERVICIO.id]);

    act(() => result.current.removeLine(SERVICIO.id));
    expect(result.current.cart).toHaveLength(0);
  });
});

describe("useSales · filtros y lector de código", () => {
  it("filtra por texto, SKU y categoría", async () => {
    const { result } = await renderSales();

    act(() => result.current.setSearch("ag"));
    expect(result.current.filtered.map((p) => p.id)).toEqual([AGOTADO.id]);

    act(() => result.current.setSearch("sku-"));
    expect(result.current.filtered.map((p) => p.id)).toEqual([AGOTADO.id]);

    act(() => result.current.setSearch(""));
    act(() => result.current.setCat(2));
    expect(result.current.filtered.map((p) => p.id)).toEqual([SERVICIO.id]);
  });

  it("Enter agrega el producto encontrado por código y limpia la búsqueda", async () => {
    apiMock.getProductByCode.mockResolvedValue(CAFE);
    const { result } = await renderSales();
    act(() => result.current.setSearch("750123"));

    await act(async () => {
      await result.current.onSearchKey(enter());
    });

    expect(apiMock.getProductByCode).toHaveBeenCalledWith("750123");
    expect(result.current.cart.map((l) => l.product.id)).toEqual([CAFE.id]);
    expect(result.current.search).toBe("");
  });

  it("Enter agrega el único resultado filtrado cuando no hay código exacto", async () => {
    const { result } = await renderSales();
    act(() => result.current.setSearch("Café"));

    await act(async () => {
      await result.current.onSearchKey(enter());
    });

    expect(result.current.cart.map((l) => l.product.id)).toEqual([CAFE.id]);
    expect(result.current.search).toBe("");
  });

  it("Enter avisa cuando no hay coincidencias y no toca el carrito", async () => {
    const { result } = await renderSales();
    act(() => result.current.setSearch("zzz"));

    await act(async () => {
      await result.current.onSearchKey(enter());
    });

    expect(result.current.cart).toHaveLength(0);
    expect(toastMock).toHaveBeenCalledWith("No se encontró un producto con ese código", "err");
  });

  it("ignora otras teclas y la búsqueda vacía", async () => {
    const { result } = await renderSales();

    await act(async () => {
      await result.current.onSearchKey({ key: "a" } as KeyboardEvent<HTMLInputElement>);
      await result.current.onSearchKey(enter());
    });

    expect(apiMock.getProductByCode).not.toHaveBeenCalled();
  });
});

describe("useSales · cobro", () => {
  it("no deja cobrar sin caja abierta", async () => {
    apiMock.getCashSession.mockResolvedValue(null);
    const { result } = await renderSales();
    act(() => result.current.addProduct(CAFE));

    expect(result.current.cash).toBeNull();
    expect(result.current.canCharge).toBe(false);
  });

  it("en efectivo exige pago suficiente; con tarjeta no", async () => {
    const { result } = await renderSales();
    act(() => result.current.addProduct(CAFE));

    expect(result.current.canCharge).toBe(true);

    act(() => result.current.setPaid("10"));
    expect(result.current.canCharge).toBe(false);

    act(() => result.current.setMethod("card"));
    expect(result.current.canCharge).toBe(true);
  });

  it("envía importes en centavos, limpia el carrito y guarda el ticket", async () => {
    const { result } = await renderSales();
    act(() => result.current.addProduct(CAFE));
    act(() => result.current.addProduct(CAFE));
    act(() => result.current.changeDiscount("1.00"));

    await act(async () => {
      await result.current.charge();
    });

    expect(apiMock.createSale).toHaveBeenCalledTimes(1);
    expect(apiMock.createSale.mock.calls[0][0]).toMatchObject({
      customerId: null,
      discount: 100,
      paymentMethod: "cash",
      amountPaid: 5098,
      items: [{ productId: CAFE.id, quantity: 2, unitPrice: 2599, discount: 0 }],
    });
    expect(result.current.cart).toHaveLength(0);
    expect(result.current.discount).toBe("");
    expect(result.current.paid).toBe("");
    expect(result.current.done).not.toBeNull();
    expect(result.current.busy).toBe(false);
  });

  it("renueva el token cuando cambia la venta", async () => {
    const { result } = await renderSales();

    act(() => result.current.addProduct(CAFE));
    await act(async () => {
      await result.current.charge();
    });
    const first = apiMock.createSale.mock.calls[0][0].clientToken;

    act(() => result.current.addProduct(CAFE));
    act(() => result.current.changeDiscount("1.00"));
    await act(async () => {
      await result.current.charge();
    });
    const second = apiMock.createSale.mock.calls[1][0].clientToken;

    expect(first).not.toBe(second);
  });

  it("avisa cuando el núcleo devuelve una venta ya registrada", async () => {
    apiMock.createSale.mockResolvedValue(detail({ replayed: true }));
    const { result } = await renderSales();
    act(() => result.current.addProduct(CAFE));

    await act(async () => {
      await result.current.charge();
    });

    expect(toastMock).toHaveBeenCalledWith(expect.stringContaining("no se duplicó"));
  });

  it("si el cobro falla, avisa y conserva el carrito", async () => {
    apiMock.createSale.mockRejectedValue(new Error("Abre la caja antes de registrar ventas"));
    const { result } = await renderSales();
    act(() => result.current.addProduct(CAFE));

    await act(async () => {
      await result.current.charge();
    });

    expect(toastMock).toHaveBeenCalledWith("Abre la caja antes de registrar ventas", "err");
    expect(result.current.cart).toHaveLength(1);
    expect(result.current.done).toBeNull();
    expect(result.current.busy).toBe(false);
  });

  it("resetSale deja la venta lista para el siguiente cliente", async () => {
    const { result } = await renderSales();
    act(() => result.current.addProduct(CAFE));
    act(() => result.current.changeDiscount("2.00"));
    act(() => result.current.setPaid("50"));
    act(() => result.current.setMethod("card"));

    act(() => result.current.resetSale());

    expect(result.current.cart).toHaveLength(0);
    expect(result.current.discount).toBe("");
    expect(result.current.paid).toBe("");
    expect(result.current.customerId).toBe("");
    expect(result.current.method).toBe("cash");
  });
});
