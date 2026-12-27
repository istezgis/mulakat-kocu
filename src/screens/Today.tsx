/** Çalışma masası: soru doğrudan ekranda, yanında konu haritası ve işlere hazırlık. */
import type { JobReadiness, Overview, Scope, Writing } from "../api";
import { ErrorNote } from "../ErrorNote";
import { ExerciseBox } from "../exercise/ExerciseBox";
import { type Texts, useTexts } from "../i18n";
import type { Loaded } from "../load";
import type { JobChoice } from "./Jobs";
import { Quiz } from "../quiz/Quiz";
import { JobsReadiness } from "../today/JobsReadiness";
import { TopicMap } from "../today/TopicMap";
import { Traps } from "../today/Traps";
import type { Round, RoundControl } from "../today/useRound";
import { Week } from "../today/Week";
import { Busy, WritingNote } from "../ui";

type Props = {
  overview: Overview;
  readiness: Loaded<JobReadiness[]>;
  round: RoundControl;
  writing: Writing | undefined;
  active: boolean;
  onStart: (scope: Scope, name?: string) => void;
  onRefresh: () => void;
  onOpenJob: (id: JobChoice) => void;
};

export function Today({ overview, readiness, round: control, writing, active, onStart, onRefresh, onOpenJob }: Props) {
  const t = useTexts();
  const { round, start, touched } = control;
  const daily = round.scope.mode === "daily";
  const again = () => void start(round.scope, round.name);
  return (
    <div className="desk">
      <header className="desk-top">
        <div>
          <h1>{titleOf(round, t)}</h1>
          {daily ? (
            <p className="muted">
              {overview.answered === 0 ? t.today.first : overview.due > 0 ? t.today.due(overview.due) : t.today.clear}
            </p>
          ) : (
            <button className="quiet" onClick={() => onStart({ mode: "daily" })}>
              {t.today.back}
            </button>
          )}
        </div>
        <Week days={overview.recent_days} streak={overview.streak} />
      </header>

      <div className="desk-main">
        <section className="sheet" aria-label={titleOf(round, t)}>
          {round.failure ? (
            <ErrorNote failure={round.failure} onRetry={again} />
          ) : round.questions ? (
            <Quiz
              key={round.key}
              questions={round.questions}
              topics={overview.topics}
              exercise={round.scope.mode === "exercise" ? round.scope.id : null}
              active={active}
              onTouch={() => (touched.current = true)}
              onAnswered={onRefresh}
              onAgain={again}
            />
          ) : (
            <Busy>{t.common.loading}</Busy>
          )}
        </section>
        <WritingNote writing={writing} />
        <ExerciseBox />
        <Traps traps={overview.traps} />
      </div>

      <aside className="desk-side">
        <TopicMap topics={overview.topics} onStart={onStart} />
        <JobsReadiness readiness={readiness} onOpen={onOpenJob} />
      </aside>
    </div>
  );
}

function titleOf(round: Round, t: Texts): string {
  switch (round.scope.mode) {
    case "daily":
      return t.today.title;
    case "weak":
      return t.today.weakTitle;
    case "topics":
      return t.today.roundOf(round.name ?? t.nav.topics);
    case "exercise":
      return round.name ?? t.exercise.title;
  }
}
