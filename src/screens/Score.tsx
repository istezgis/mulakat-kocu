import { useState } from "react";
import { api, type JobReadiness, type Scope } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { type Loaded, useLoad } from "../load";
import { JobTable } from "../score/JobTable";
import { PastExercises } from "../score/PastExercises";
import { TopicTable } from "../score/TopicTable";
import { Busy, Choice } from "../ui";

type Props = {
  readiness: Loaded<JobReadiness[]>;
  onStart: (scope: Scope, name?: string) => void;
  onToday: () => void;
  onOpenJob: (job: number) => void;
};

export function Score({ readiness, onStart, onToday, onOpenJob }: Props) {
  const t = useTexts();
  const board = useLoad(api.scoreBoard);
  const [view, setView] = useState<"topics" | "jobs">("topics");
  if (!board.data) {
    return (
      <>
        <h1>{t.score.title}</h1>
        {board.failure ? (
          <ErrorNote failure={board.failure} onRetry={() => void board.reload()} />
        ) : (
          <Busy>{t.common.loading}</Busy>
        )}
      </>
    );
  }
  const { answered, accuracy, overconfident, streak, topics, exercises } = board.data;
  const facts: [string, string | number][] = [
    [t.score.answered, answered],
    [t.score.accuracy, accuracy === null ? t.common.unmeasured : t.common.percent(accuracy)],
    [t.score.overconfident, overconfident],
    [t.score.streak, streak],
  ];
  return (
    <>
      <header className="score-top">
        <h1>{t.score.title}</h1>
        {answered > 0 && (
          <dl className="tally">
            {facts.map(([label, value]) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
        )}
      </header>
      {answered === 0 && (
        <p className="row">
          <span>{t.score.empty}</span>
          <button className="primary" onClick={onToday}>
            {t.score.goToday}
          </button>
        </p>
      )}
      <Choice
        label={t.score.view}
        value={view}
        options={{ topics: t.score.byTopic, jobs: t.score.byJob }}
        onChange={setView}
      />
      {view === "topics" ? (
        <TopicTable rows={topics} onStart={onStart} />
      ) : readiness.failure ? (
        <ErrorNote failure={readiness.failure} onRetry={() => void readiness.reload()} />
      ) : !readiness.data ? (
        <Busy>{t.common.loading}</Busy>
      ) : readiness.data.length === 0 ? (
        <p className="muted">{t.score.noJobs}</p>
      ) : (
        <JobTable rows={readiness.data} onStart={onStart} onOpen={onOpenJob} />
      )}
      <PastExercises exercises={exercises} onStart={onStart} />
    </>
  );
}
