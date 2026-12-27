import { useState } from "react";
import { api, type JobReadiness, type Overview, type Scope } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { type Loaded, useLoad } from "../load";
import { JobTable } from "../score/JobTable";
import { PastExercises } from "../score/PastExercises";
import { TopicTable } from "../score/TopicTable";
import { Traps } from "../score/Traps";
import { Busy, Choice } from "../ui";

type Props = {
  readiness: Loaded<JobReadiness[]>;
  traps: Overview["traps"];
  onStart: (scope: Scope, name?: string) => void;
  onToday: () => void;
  onOpenJob: (job: number) => void;
};

export function Score({ readiness, traps, onStart, onToday, onOpenJob }: Props) {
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
  const { answered, accuracy, overconfident, topics, exercises } = board.data;
  return (
    <>
      <header className="screen-head">
        <div>
          <h1>{t.score.title}</h1>
          <p className="muted">{accuracy === null ? t.score.empty : t.score.sum(answered, t.common.percent(accuracy), overconfident)}</p>
        </div>
        {answered === 0 && (
          <button className="primary" onClick={onToday}>
            {t.score.goToday}
          </button>
        )}
      </header>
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
      <div className="pair">
        <PastExercises exercises={exercises} onStart={onStart} />
        <Traps traps={traps} />
      </div>
    </>
  );
}
