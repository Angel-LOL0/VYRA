import { FormEvent, useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { cents, centsToInput, errText, num } from "../../lib";
import type { Category, Product } from "../../types";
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
}

export function useProducts() {
  const { money, toast, settings } = useApp();
  const [products, setProducts] = useState<Product[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [search, setSearch] = useState("");
  const [showInactive, setShowInactive] = useState(false);
  const [form, setForm] = useState<FormState | null>(null);
  const [catModal, setCatModal] = useState(false);
  const [newCat, setNewCat] = useState("");

  const load = async () => {
    try {
      const [p, c] = await Promise.all([api.listProducts(search, showInactive), api.listCategories()]);
      setProducts(p);
      setCategories(c);
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search, showInactive]);

  const blank = (): FormState => ({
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
      });
      toast("Producto guardado");
      setForm(null);
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const remove = async (p: Product) => {
    if (!confirm(`¿Desactivar «${p.name}»? Seguirá en el historial de ventas.`)) return;
    try {
      await api.deleteProduct(p.id);
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const addCategory = async () => {
    if (!newCat.trim()) return;
    try {
      await api.saveCategory(newCat);
      setNewCat("");
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const removeCategory = async (id: number) => {
    try {
      await api.deleteCategory(id);
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const set = <K extends keyof FormState>(k: K, v: FormState[K]) =>
    setForm((f) => (f ? { ...f, [k]: v } : f));
  const margin = form && cents(form.price) > 0 ? ((cents(form.price) - cents(form.cost)) / cents(form.price)) * 100 : null;
  const catalog = useCatalogIO(load);

  return {
    money,
    products,
    categories,
    search,
    setSearch,
    showInactive,
    setShowInactive,
    form,
    openNew: () => setForm(blank()),
    openEdit: (p: Product) => setForm(edit(p)),
    closeForm: () => setForm(null),
    set,
    margin,
    submit,
    remove,
    catModal,
    openCats: () => setCatModal(true),
    closeCats: () => setCatModal(false),
    newCat,
    setNewCat,
    addCategory,
    removeCategory,
    catalog,
  };
}

export type ProductsModel = ReturnType<typeof useProducts>;
