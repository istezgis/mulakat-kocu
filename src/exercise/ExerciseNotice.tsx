import type { NewExercise } from "../api";
import { ErrorNote } from "../ErrorNote";
import { type Texts, useTexts } from "../i18n";
import { Busy } from "../ui";
import { useExercise } from "./ExerciseContext";

/** Egzersizin aşaması ve sonucu. Kutunun olmadığı ekranlarda sayfanın üstünde görünür. */
export function ExerciseNotice() {
  const t = useTexts();
  const { making, create, cancel, dismiss, open } = useExercise();
  switch (making.at) {
    case "idle":
      return null;
    case "making":
      return (
        <div className="notice">
          <Busy onCancel={cancel}>{t.exercise.phase[making.phase]}</Busy>
          <p className="muted">{t.exercise.wait}</p>
        </div>
      );
    case "failed":
      if (making.failure.code === "cancelled") {
        return (
          <p className="notice muted" role="status">
            {t.exercise.cancelled}
          </p>
        );
      }
      return (
        <div className="notice">
          <ErrorNote failure={making.failure} onRetry={create} />
        </div>
      );
    case "done":
      return (
        <div className="notice row">
          <p role="status">{describe(making.made, t)}</p>
          {making.made.passed > 0 && !making.opened && (
            <button className="primary" onClick={open}>
              {t.exercise.open}
            </button>
          )}
          <button className="quiet" onClick={dismiss}>
            {t.common.close}
          </button>
        </div>
      );
  }
}

function describe({ asked, passed, source, other_level }: NewExercise, all: Texts) {
  const t = all.exercise;
  if (passed === 0) return source === "ready" ? t.noneReady : t.none;
  if (source === "ready") {
    return [t.resultReady(asked, passed), other_level > 0 && all.level.exercise(other_level)].filter(Boolean).join(" ");
  }
  return passed === asked ? t.allPassed(asked) : t.result(asked, passed);
}
