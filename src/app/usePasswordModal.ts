import { FormEvent, useState } from "react";
import { api } from "../api";
import { useApp } from "../context";
import { errText } from "../lib";

export function usePasswordModal(onClose: () => void) {
  const { toast } = useApp();
  const [oldP, setOldP] = useState("");
  const [newP, setNewP] = useState("");

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try {
      await api.changePassword(oldP, newP);
      toast("Contraseña actualizada");
      onClose();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  return { oldP, setOldP, newP, setNewP, submit };
}
