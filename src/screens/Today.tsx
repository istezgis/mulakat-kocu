import type { Overview, Scope, Writing } from "../api";
import { useTexts } from "../i18n";
import { WritingNote } from "../ui";

/** crates/core/src/mastery.rs içindeki WEAK_BELOW ile aynı eşik. */
export const WEAK_BELOW = 0.6;

type Props = { overview: Overview; writing: Writing | undefined; onStart: (scope: Scope) => void; onAddJobs: () => void };

export function Today({ overview, writing, onStart, onAddJobs }: Props) {
  const t = useTexts();
  const weak = overview.topics.filter((topic) => topic.score !== null && topic.score < WEAK_BELOW);
  const measured = overview.topics.some((topic) => topic.score !== null);
  const title =
    overview.answered === 0 ? t.today.first : overview.due > 0 ? t.today.due(overview.due) : t.today.clear;

  return (
    <>
      <header className="hero">
        <h1>{title}</h1>
        <div className="row">
          <button className="primary" onClick={() => onStart({ mode: "daily" })}>
            {t.today.start}
          </button>
          <span className="muted">{t.today.length}</span>
        </div>
      </header>

      {overview.jobs.length === 0 && (
        <p>
          <button className="quiet" onClick={onAddJobs}>
            {t.today.addJobs}
          </button>{" "}
          <span className="muted">{t.today.addJobsHint}</span>
        </p>
      )}
      <WritingNote writing={writing} />
      {overview.answered > 0 && <Week days={overview.recent_days} streak={overview.streak} />}

      {overview.answered > 0 && (
        <section>
          <h2>{t.today.weak}</h2>
          {weak.length > 0 ? (
            <>
              <ul className="plain-list">
                {weak.slice(0, 3).map((topic) => (
                  <li key={topic.id} className="spread">
                    <span>{topic.name}</span>
                    <span className="bad">{t.topics.score(topic.score ?? 0)}</span>
                  </li>
                ))}
              </ul>
              <button className="quiet" onClick={() => onStart({ mode: "weak" })}>
                {t.today.weakStart}
              </button>
            </>
          ) : (
            <p className="muted">{measured ? t.today.weakClear : t.today.weakNone}</p>
          )}
        </section>
      )}

      {overview.traps.length > 0 && (
        <section>
          <h2>{t.today.traps}</h2>
          <p className="muted">{t.today.trapsHint}</p>
          <ul className="traps">
            {overview.traps.slice(0, 5).map((trap) => (
              <li key={trap.question}>
                <details>
                  <summary>{trap.question}</summary>
                  <p className="annotation">{trap.explain}</p>
                </details>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

/** Son yedi gün, soldan sağa eskiden bugüne. */
function Week({ days, streak }: { days: boolean[]; streak: number }) {
  const t = useTexts();
  const name = new Intl.DateTimeFormat(t.locale, { weekday: "short" });
  const ordered = days.map((active, ago) => ({ active, ago })).reverse();
  return (
    <section className="week">
      <p>{t.today.streak(streak)}</p>
      <ol>
        {ordered.map(({ active, ago }) => (
          <li key={ago} className={active ? "active" : undefined}>
            {name.format(new Date(Date.now() - ago * 86_400_000))}
          </li>
        ))}
      </ol>
    </section>
  );
}
