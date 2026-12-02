import { FormEvent, useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText } from "../../lib";
import type { Customer } from "../../types";

export interface FormState {
  id?: number;
  name: string;
  phone: string;
  email: string;
  address: string;
}

const blank: FormState = { name: "", phone: "", email: "", address: "" };

export function useCustomers() {
  const { money, toast, isAdmin } = useApp();
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [search, setSearch] = useState("");
  const [form, setForm] = useState<FormState | null>(null);

  const load = async () => {
    try {
      setCustomers(await api.listCustomers(search));
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search]);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!form) return;
    try {
      await api.saveCustomer({
        id: form.id,
        name: form.name,
        phone: form.phone || null,
        email: form.email || null,
        address: form.address || null,
      });
      toast("Cliente guardado");
      setForm(null);
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const remove = async (c: Customer) => {
    if (!confirm(`¿Eliminar a «${c.name}»? Sus ventas se conservarán sin cliente asignado.`)) return;
    try {
      await api.deleteCustomer(c.id);
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const set = <K extends keyof FormState>(k: K, v: string) =>
    setForm((f) => (f ? { ...f, [k]: v } : f));

  return {
    money,
    isAdmin,
    customers,
    search,
    setSearch,
    form,
    openNew: () => setForm({ ...blank }),
    openEdit: (c: Customer) =>
      setForm({ id: c.id, name: c.name, phone: c.phone ?? "", email: c.email ?? "", address: c.address ?? "" }),
    closeForm: () => setForm(null),
    set,
    submit,
    remove,
  };
}

export type CustomersModel = ReturnType<typeof useCustomers>;
