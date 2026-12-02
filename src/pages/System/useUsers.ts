import { FormEvent, useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText } from "../../lib";
import type { Role, User } from "../../types";

export interface UserForm {
  id?: number;
  username: string;
  displayName: string;
  role: Role;
  password: string;
  active: boolean;
}

export function useUsers() {
  const { toast, user: me } = useApp();
  const [users, setUsers] = useState<User[]>([]);
  const [form, setForm] = useState<UserForm | null>(null);

  const load = async () => {
    try {
      setUsers(await api.listUsers());
    } catch (e) {
      toast(errText(e), "err");
    }
  };
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!form) return;
    try {
      await api.saveUser({
        id: form.id,
        username: form.username,
        displayName: form.displayName,
        role: form.role,
        password: form.password || null,
        active: form.active,
      });
      toast("Usuario guardado");
      setForm(null);
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const set = <K extends keyof UserForm>(k: K, v: UserForm[K]) =>
    setForm((f) => (f ? { ...f, [k]: v } : f));

  return {
    me,
    users,
    form,
    openNew: () => setForm({ username: "", displayName: "", role: "cashier", password: "", active: true }),
    openEdit: (u: User) =>
      setForm({ id: u.id, username: u.username, displayName: u.displayName, role: u.role, password: "", active: u.active }),
    closeForm: () => setForm(null),
    set,
    submit,
  };
}

export type UsersModel = ReturnType<typeof useUsers>;
