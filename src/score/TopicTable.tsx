import type { Scope, ScoreRow } from "../api";
import { useTexts } from "../i18n";
import { StateTag } from "../ui";
import { type Column, SortTable } from "./SortTable";

export function TopicTable({ rows, onStart }: { rows: ScoreRow[]; onStart: (scope: Scope, name?: string) => void }) {
  const t = useTexts();
  const names = t.score.columns;
  const day = new Intl.DateTimeFormat(t.locale, { day: "numeric", month: "short" });
  const columns: Column<ScoreRow>[] = [
    { key: "topic", label: names.topic, value: (row) => row.name, show: (row) => row.name, text: true },
    { key: "state", label: names.state, value: (row) => row.score, show: (row) => <StateTag state={row.state} />, text: true },
    {
      key: "level",
      label: names.level,
      value: (row) => ["easy", "medium", "hard"].indexOf(row.level),
      show: (row) => t.level.names[row.level],
      text: true,
    },
    { key: "score", label: names.score, value: (row) => row.score, show: (row) => (row.score === null ? "" : t.common.percent(row.score)) },
    { key: "answered", label: names.answered, value: (row) => row.answered, show: (row) => row.answered, minor: true },
    {
      key: "accuracy",
      label: names.accuracy,
      value: (row) => row.accuracy,
      show: (row) => (row.accuracy === null ? <span className="muted">{t.score.noChange}</span> : t.common.percent(row.accuracy)),
      minor: true,
    },
    { key: "overconfident", label: names.overconfident, value: (row) => row.overconfident, show: (row) => row.overconfident },
    {
      key: "change",
      label: names.change,
      value: (row) => row.change,
      show: (row) => (row.change === null ? <span className="muted">{t.score.noChange}</span> : t.score.points(row.change)),
      minor: true,
    },
    {
      key: "last",
      label: names.last,
      value: (row) => row.last,
      show: (row) => (row.last === null ? <span className="muted">{t.score.never}</span> : day.format(row.last * 1000)),
      minor: true,
    },
  ];
  return (
    <SortTable
      label={t.score.byTopic}
      locale={t.locale}
      rows={rows}
      columns={columns}
      start="score"
      idOf={(row) => row.id}
      actionLabel={t.common.study}
      action={(row) => (
        <button
          className="secondary small"
          aria-label={`${row.name}: ${t.common.study}`}
          onClick={() => onStart({ mode: "topics", ids: [row.id] }, row.name)}
        >
          {t.common.study}
        </button>
      )}
    />
  );
}
