/** Bugün: ortada tek soru, en altta konuların durumu. Egzersiz kutusu istenince açılır. */
import { useRef, useState } from "react";
import { type Failure, type LevelChoice, type Overview, type Scope, toFailure, type Writing } from "../api";
import { ErrorNote } from "../ErrorNote";
import { ExerciseBox, ExerciseToggle } from "../exercise/ExerciseBox";
import { ExerciseNotice } from "../exercise/ExerciseNotice";
import { LevelPick } from "../LevelPick";
import { type Texts, useTexts } from "../i18n";
import { Quiz } from "../quiz/Quiz";
import { Band } from "../today/Band";
import { RoundEnd } from "../today/RoundEnd";
import type { Round, RoundControl } from "../today/useRound";
import { Busy, WritingNote } from "../ui";

type Props = {
  overview: Overview;
  round: RoundControl;
  writing: Writing | undefined;
  /** Mentora yeni soru yazdırır. */
  onWrite: (topics?: string[]) => void;
  active: boolean;
  /** Genel seviye. */
  level: LevelChoice;
  /** `topic` verilirse yalnızca o konunun seviyesi değişir. */
  onLevel: (level: LevelChoice, topic?: string) => Promise<void>;
  onStart: (scope: Scope, name?: string) => void;
  onRefresh: () => void;
  onTopics: () => void;
};

export function Today({ overview, round: control, writing, onWrite, active, level, onLevel, onStart, onRefresh, onTopics }: Props) {
  const t = useTexts();
  const { round, start, touched } = control;
  const [failure, setFailure] = useState<Failure>();
  // Tek konuluk turda, konunun kendi seviyesi varsa seçici onu gösterir ve onu değiştirir.
  const ids = round.scope.mode === "topics" ? round.scope.ids : [];
  const own = ids.length === 1 ? overview.topics.find((topic) => topic.id === ids[0] && topic.own_level) : undefined;
  const pick = async (next: LevelChoice) => {
    setFailure(undefined);
    try {
      await onLevel(next, own?.id);
      again();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };
  // Tur açıldığındaki haber. Sonradan soru eklendiyse tur sonunda "kalmadı" denmez.
  const before = useRef({ key: round.key, writing });
  if (before.current.key !== round.key) before.current = { key: round.key, writing };
  const added = writing?.state === "done" && writing.count > 0 && writing !== before.current.writing;
  const again = () => void start(round.scope, round.name);
  return (
    <>
      <div className="today column">
        <div className="round-top">
          <div>
            <h1>{titleOf(round, t)}</h1>
            {round.scope.mode !== "daily" && (
              <button className="quiet" onClick={() => onStart({ mode: "daily" })}>
                {t.today.back}
              </button>
            )}
          </div>
          <div className="round-tools">
            {round.scope.mode !== "exercise" && (
              <LevelPick value={own?.own_level ?? level} onChange={(next) => void pick(next)} />
            )}
            <ExerciseToggle />
          </div>
        </div>
        {failure && <ErrorNote failure={failure} />}
        <ExerciseBox />
        <ExerciseNotice />
        <WritingNote writing={writing} onRetry={onWrite} />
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
            end={
              <RoundEnd
                round={round}
                overview={overview}
                writing={writing?.state === "started"}
                added={added}
                onWrite={onWrite}
                onStart={onStart}
              />
            }
          />
        ) : (
          <Busy>{t.common.loading}</Busy>
        )}
      </div>
      <Band topics={overview.topics} onStart={onStart} onAll={onTopics} />
    </>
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
    case "due":
      return t.today.dueTitle;
    case "mistakes":
      return t.today.mistakesTitle;
    case "exercise":
      return round.name ?? t.exercise.title;
  }
}
