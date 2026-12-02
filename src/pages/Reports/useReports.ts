import { useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText } from "../../lib";
import type { Dashboard, Report } from "../../types";

export const PERIODS = [
  { days: 7, label: "7 días" },
  { days: 30, label: "30 días" },
  { days: 90, label: "90 días" },
];

export function useReports() {
  const { money, toast } = useApp();
  const [days, setDays] = useState(7);
  const [dash, setDash] = useState<Dashboard | null>(null);
  const [report, setReport] = useState<Report | null>(null);

  useEffect(() => {
    api.getDashboard().then(setDash).catch((e) => toast(errText(e), "err"));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    api.getReport(days).then(setReport).catch((e) => toast(errText(e), "err"));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [days]);

  const max = report ? Math.max(...report.byDay.map((d) => d.total), 1) : 1;
  const ticket = report && report.totals.count > 0 ? Math.round(report.totals.total / report.totals.count) : 0;

  return { money, days, setDays, dash, report, max, ticket };
}

export type ReportsModel = ReturnType<typeof useReports>;
