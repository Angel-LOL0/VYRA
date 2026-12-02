import { useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText } from "../../lib";
import type { VerifyReport } from "../../types";

export function useVerify() {
  const { toast } = useApp();
  const [report, setReport] = useState<VerifyReport | null>(null);
  const [busy, setBusy] = useState(false);

  const run = async () => {
    setBusy(true);
    try {
      setReport(await api.verifyIntegrity());
    } catch (e) {
      toast(errText(e), "err");
    } finally {
      setBusy(false);
    }
  };

  return { report, busy, run };
}
