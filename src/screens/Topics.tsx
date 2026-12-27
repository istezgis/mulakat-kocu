import { useState } from "react";
import { api, type Failure, type Scope, type Topic, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { byArea } from "../areas";
import { ExerciseBox } from "../exercise/ExerciseBox";
import { useTexts } from "../i18n";
import { AreaMark, Confirm, Notches, ScoreText } from "../ui";

type Props = {
  topics: Topic[];
  onStart: (scope: Scope, name?: string) => void;
  onChange: () => Promise<void>;
};

export function Topics({ topics, onStart, onChange }: Props) {
  const t = useTexts();
  const [failed, setFailed] = useState<{ failure: Failure; id: string }>();

  const remove = async (id: string) => {
    setFailed(undefined);
    try {
      await api.removeTopic(id);
      await onChange();
    } catch (error) {
      setFailed({ failure: toFailure(error), id });
    }
  };

  return (
    <>
      <header>
        <h1>{t.topics.title}</h1>
        <p className="muted">{t.topics.hint}</p>
      </header>
      <ExerciseBox />
      {failed && <ErrorNote failure={failed.failure} onRetry={() => void remove(failed.id)} />}
      <div className="areas">
        {byArea(topics).map(({ area, topics }) => (
          <section key={area}>
            <h2 className="area-title">
              <AreaMark area={area} />
              {t.areas[area]}
            </h2>
            <ul className="lines">
              {topics.map((topic) => (
                <li key={topic.id} className="topic-line">
                  <h3>{topic.name}</h3>
                  <ScoreText score={topic.score} />
                  <button
                    className="secondary small"
                    aria-label={`${topic.name}: ${t.common.study}`}
                    onClick={() => onStart({ mode: "topics", ids: [topic.id] }, topic.name)}
                  >
                    {t.common.study}
                  </button>
                  <div className="topic-more">
                    <Notches topic={topic} />
                    <p className="muted small-text">
                      {t.topics.seen(topic.seen, topic.total)}
                      {topic.jobs > 0 && `, ${t.topics.jobs(topic.jobs)}`}
                    </p>
                  </div>
                  {topic.own && (
                    <Confirm
                      label={t.common.remove}
                      name={`${topic.name}: ${t.topics.removeTopic}`}
                      question={t.topics.removeAsk(topic.name)}
                      onConfirm={() => void remove(topic.id)}
                    />
                  )}
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </>
  );
}
