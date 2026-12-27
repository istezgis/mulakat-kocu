import type { Scope, Topic } from "../api";
import { useTexts } from "../i18n";
import { WEAK_BELOW } from "./Today";

export function Topics({ topics, onStart }: { topics: Topic[]; onStart: (scope: Scope) => void }) {
  const t = useTexts();
  return (
    <>
      <h1>{t.topics.title}</h1>
      <p className="muted">{t.topics.hint}</p>
      <ul className="rows">
        {topics.map((topic) => (
          <li key={topic.id}>
            <div className="grow">
              <h2>{topic.name}</h2>
              <p className="muted">
                {t.topics.seen(topic.seen, topic.total)}
                {topic.jobs > 0 && `, ${t.topics.jobs(topic.jobs)}`}
              </p>
            </div>
            <Score score={topic.score} />
            <button
              className="quiet"
              aria-label={`${topic.name}: ${t.topics.study}`}
              onClick={() => onStart({ mode: "topics", ids: [topic.id] })}
            >
              {t.topics.study}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

function Score({ score }: { score: number | null }) {
  const t = useTexts();
  if (score === null) return <p className="score muted">{t.topics.unmeasured}</p>;
  return (
    <div className={score < WEAK_BELOW ? "score bad" : "score good"}>
      <span>{t.topics.score(score)}</span>
      <span className="bar" aria-hidden="true">
        <span style={{ width: `${Math.round(score * 100)}%` }} />
      </span>
    </div>
  );
}
