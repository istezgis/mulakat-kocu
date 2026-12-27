import { useTexts } from "../i18n";

/** Son yedi gün, soldan sağa eskiden bugüne. */
export function Week({ days, streak }: { days: boolean[]; streak: number }) {
  const t = useTexts();
  const short = new Intl.DateTimeFormat(t.locale, { weekday: "short" });
  const long = new Intl.DateTimeFormat(t.locale, { weekday: "long" });
  const ordered = days.map((active, ago) => ({ active, day: new Date(Date.now() - ago * 86_400_000) })).reverse();
  return (
    <div className="week">
      <p className="muted">{streak > 1 ? t.today.streak(streak) : t.today.week}</p>
      <ol>
        {ordered.map(({ active, day }) => (
          <li
            key={day.getTime()}
            className={active ? "active" : undefined}
            aria-label={`${long.format(day)}: ${active ? t.today.worked : t.today.notWorked}`}
          >
            <span aria-hidden="true">{short.format(day)}</span>
          </li>
        ))}
      </ol>
    </div>
  );
}
