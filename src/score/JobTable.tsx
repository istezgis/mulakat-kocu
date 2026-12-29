import type { JobReadiness, Scope } from "../api";
import { useTexts } from "../i18n";
import { StateTag } from "../ui";
import { type Column, SortTable } from "./SortTable";

type Props = { rows: JobReadiness[]; onStart: (scope: Scope, name?: string) => void; onOpen: (job: number) => void };

export function JobTable({ rows, onStart, onOpen }: Props) {
  const t = useTexts();
  const names = t.score.columns;
  const nameOf = (row: JobReadiness) => row.company || row.role;
  const columns: Column<JobReadiness>[] = [
    {
      key: "job",
      label: names.job,
      value: nameOf,
      show: (row) => (
        <button className="quiet job-cell" onClick={() => onOpen(row.job)}>
          {nameOf(row)}
          {row.company && <span className="muted">{row.role}</span>}
        </button>
      ),
      text: true,
    },
    { key: "state", label: names.state, value: (row) => row.score, show: (row) => <StateTag state={row.state} />, text: true },
    { key: "score", label: names.score, value: (row) => row.score, show: (row) => (row.score === null ? "" : t.common.percent(row.score)) },
    {
      key: "rehearsal",
      label: names.rehearsal,
      value: (row) => row.rehearsal?.score ?? null,
      show: (row) => (row.rehearsal ? t.common.percent(row.rehearsal.score) : ""),
      minor: true,
    },
    {
      key: "unmeasured",
      label: names.unmeasured,
      value: (row) => row.unmeasured,
      show: (row) => t.common.percent(row.unmeasured),
      minor: true,
    },
    {
      key: "gap",
      label: names.gap,
      value: (row) => row.gap?.text ?? null,
      show: (row) =>
        row.gap ? row.gap.text : <span className="muted">{t.score.noGap}</span>,
      text: true,
    },
    { key: "shared", label: names.shared, value: (row) => row.gap?.jobs ?? null, show: (row) => row.gap?.jobs ?? "", minor: true },
  ];
  return (
    <SortTable
      label={t.score.byJob}
      locale={t.locale}
      rows={rows}
      columns={columns}
      start="score"
      idOf={(row) => row.job}
      actionLabel={t.common.study}
      action={(row) => (
        <button
          className="secondary small"
          aria-label={`${nameOf(row)}: ${t.common.study}`}
          disabled={row.rows.length === 0}
          // Açık varsa önce o konu; yoksa işin bütün konuları.
          onClick={() => onStart({ mode: "topics", ids: row.gap ? [row.gap.topic] : row.rows.map((one) => one.topic) }, row.gap?.text ?? nameOf(row))}
        >
          {t.common.study}
        </button>
      )}
    />
  );
}
