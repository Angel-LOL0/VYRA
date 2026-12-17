import { FormEvent, useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { cents, centsToInput, errText, num } from "../../lib";
import type { Category, PackagingType, Product, SaleUnit } from "../../types";
import { useCatalogIO } from "./useCatalogIO";

export interface FormState {
  id?: number;
  sku: string;
  barcode: string;
  name: string;
  categoryId: string;
  price: string;
  cost: string;
  stock: string;
  minStock: string;
  taxRate: string;
  trackStock: boolean;
  active: boolean;
  saleUnit: SaleUnit;
  packagingType: PackagingType;
  packSize: string;
  wholesalePrice: string;
}

export function useProducts() {
  const { money, toast, settings } = useApp();
  const [products, setProducts] = useState<Product[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [search, setSearch] = useState("");
  const [showInactive, setShowInactive] = useState(false);
  const [form, setForm] = useState<FormState | null>(null);

  const load = async () => {
    const [p, c] = await Promise.all([
      api.listProducts(search || undefined, showInactive),
      api.listCategories(),
    ]);
    setProducts(p);
    setCategories(c);
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search, showInactive]);

  const openNew = (): FormState => ({
    sku: "",
    barcode: "",
    name: "",
    categoryId: "",
    price: "",
    cost: "",
    stock: "0",
    minStock: "0",
    taxRate: settings.default_tax || "16",
    trackStock: true,
    active: true,
    saleUnit: "pz",
    packagingType: "unit",
    packSize: "1",
    wholesalePrice: "",
  });

  const edit = (p: Product): FormState => ({
    id: p.id,
    sku: p.sku ?? "",
    barcode: p.barcode ?? "",
    name: p.name,
    categoryId: p.categoryId ? String(p.categoryId) : "",
    price: centsToInput(p.price),
    cost: centsToInput(p.cost),
    stock: String(p.stock),
    minStock: String(p.minStock),
    taxRate: String(p.taxRate),
    trackStock: p.trackStock,
    active: p.active,
    saleUnit: p.saleUnit ?? "pz",
    // Presentación no se persiste en BD: valor local por defecto al editar.
    packagingType: p.packagingType ?? "unit",
    packSize: String(p.packSize ?? 1),
    wholesalePrice: p.wholesalePrice ? centsToInput(p.wholesalePrice) : "",
  });

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!form) return;
    try {
      await api.saveProduct({
        id: form.id,
        sku: form.sku || null,
        barcode: form.barcode || null,
        name: form.name,
        categoryId: form.categoryId ? Number(form.categoryId) : null,
        price: cents(form.price),
        cost: cents(form.cost),
        stock: num(form.stock),
        minStock: num(form.minStock),
        taxRate: num(form.taxRate),
        trackStock: form.trackStock,
        active: form.active,
        saleUnit: form.saleUnit,
        wholesalePrice: form.wholesalePrice ? cents(form.wholesalePrice) : 0,
      });
      toast("Producto guardado");
      setForm(null);
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const remove = async (p: Product) => {
    if (!confirm(`¿Dar de baja «${p.name}»? Ya no aparecerá en el punto de venta.`)) return;
    try {
      await api.deleteProduct(p.id);
      toast("Producto dado de baja");
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const addCategory = async () => {
    const name = prompt("Nombre de la categoría:");
    if (!name) return;
    try {
      await api.saveCategory(name);
      toast("Categoría creada");
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const set = <K extends keyof FormState>(key: K, value: FormState[K]) =>
    setForm((f) => (f ? { ...f, [key]: value } : f));

  const margin = (() => {
    if (!form) return null;
    const price = num(form.price);
    const cost = num(form.cost);
    return price > 0 && cost > 0 ? ((price - cost) / price) * 100 : null;
  })();

  const catalog = useCatalogIO(load);

  return {
    products,
    categories,
    search,
    setSearch,
    showInactive,
    setShowInactive,
    form,
    setForm,
    openNew,
    edit,
    submit,
    remove,
    addCategory,
    set,
    money,
    margin,
    load,
    catalog,
  };
}

export type ProductsModel = ReturnType<typeof useProducts> & {
  closeForm: () => void;
};
