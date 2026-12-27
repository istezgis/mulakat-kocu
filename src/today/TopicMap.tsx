import type { Scope, Topic } from "../api";
import { byArea } from "../areas";
import { useTexts } from "../i18n";
import { AreaMark, Notches, ScoreText, WEAK_BELOW } from "../ui";

/** Bütün konular tek bakışta: alan, görülen sorular ve skor. Satırın kendisi o konunun turunu açar. */
export function TopicMap({ topics, onStart }: { topics: Topic[]; onStart: (scope: Scope, name?: string) => void }) {
  const t = useTexts();
  const weak = topics.some((topic) => topic.score !== null && topic.score < WEAK_BELOW);
  return (
    <section className="map" aria-label={t.today.map}>
      <div className="spread">
        <h2>{t.today.map}</h2>
        {weak && (
          <button className="quiet" onClick={() => onStart({ mode: "weak" })}>
            {t.today.weakStart}
          </button>
        )}
      </div>
      <p className="muted small-text">{t.today.mapHint}</p>
      {byArea(topics).map(({ area, topics }) => (
        <div key={area} className="map-area">
          <h3>
            <AreaMark area={area} />
            {t.areas[area]}
          </h3>
          <ul>
            {topics.map((topic) => (
              <li key={topic.id}>
                <button
                  className="map-row"
                  aria-label={t.today.mapRow(
                    topic.name,
                    topic.seen,
                    topic.total,
                    topic.score === null ? t.common.unmeasured : t.common.percent(topic.score),
                  )}
                  onClick={() => onStart({ mode: "topics", ids: [topic.id] }, topic.name)}
                >
                  <span className="map-name">{topic.name}</span>
                  <ScoreText score={topic.score} />
                  <Notches topic={topic} />
                  <span className="map-count">
                    {topic.seen}/{topic.total}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </section>
  );
}
