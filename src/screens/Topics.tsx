/** Konular: ölçülenler durumuna göre üç grupta, ölçülmeyenler alan başlıkları altında. */
import { useState } from "react";
import { api, type Failure, type Scope, type Topic, toFailure } from "../api";
import { byArea } from "../areas";
import { ErrorNote } from "../ErrorNote";
import { ExerciseBox, ExerciseToggle } from "../exercise/ExerciseBox";
import { ExerciseNotice } from "../exercise/ExerciseNotice";
import { useTexts } from "../i18n";
import { Confirm, GROUPS } from "../ui";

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
  const card = (topic: Topic) => (
    <li key={topic.id} className="card">
      <button
        aria-label={`${topic.name}: ${t.common.study}`}
        onClick={() => onStart({ mode: "topics", ids: [topic.id] }, topic.name)}
      >
        <span>{topic.name}</span>
        <span className="muted">{describe(topic)}</span>
      </button>
      {topic.own && (
        <div className="card-more">
          <Confirm
            label={t.common.remove}
            name={`${topic.name}: ${t.topics.removeTopic}`}
            question={t.topics.removeAsk(topic.name)}
            onConfirm={() => void remove(topic.id)}
          />
        </div>
      )}
    </li>
  );
  const describe = (topic: Topic) =>
    [
      topic.score !== null && t.common.percent(topic.score),
      t.topics.seen(topic.seen, topic.total),
      topic.jobs > 0 && t.topics.jobs(topic.jobs),
    ]
      .filter(Boolean)
      .join(", ");

  const unmeasured = topics.filter((topic) => topic.state === "unmeasured");
  return (
    <>
      <header className="screen-head">
        <div>
          <h1>{t.topics.title}</h1>
          <p className="muted">{t.topics.hint}</p>
        </div>
        <ExerciseToggle />
      </header>
      <ExerciseBox />
      <ExerciseNotice />
      {failed && <ErrorNote failure={failed.failure} onRetry={() => void remove(failed.id)} />}
      {unmeasured.length < topics.length && (
        <div className="groups">
          {GROUPS.map((state) => {
            const mine = topics.filter((topic) => topic.state === state);
            return (
              <section key={state} className={`group ${state}`} aria-label={t.states[state]}>
                <h2>{t.states[state]}</h2>
                {mine.length === 0 ? <p>{t.topics.emptyGroup}</p> : <ul className="cards">{mine.map(card)}</ul>}
              </section>
            );
          })}
        </div>
      )}
      {unmeasured.length > 0 && (
        <section>
          <h2>{t.topics.unmeasured(unmeasured.length)}</h2>
          <div className="areas">
            {byArea(unmeasured).map(({ area, topics }) => (
              <section key={area}>
                <h3>{t.areas[area]}</h3>
                <ul className="cards">{topics.map(card)}</ul>
              </section>
            ))}
          </div>
        </section>
      )}
    </>
  );
}
