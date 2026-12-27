import { useId } from "react";
import type { Level } from "../api";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { Choice } from "../ui";
import { useExercise } from "./ExerciseContext";

/** Kutuyu açıp kapatan küçük düğme. Kutu istenmedikçe ekranda yer kaplamaz. */
export function ExerciseToggle() {
  const t = useTexts();
  const { asking, ask } = useExercise();
  return (
    <button className="secondary small" aria-expanded={asking} onClick={() => ask(!asking)}>
      {asking ? t.common.close : t.exercise.title}
    </button>
  );
}

/** Serbest metinle egzersiz isteme kutusu. Bugün'de ve Konular'da aynı istek durur. */
export function ExerciseBox() {
  const t = useTexts();
  const id = useId();
  const { statuses, connected, open } = useMentor();
  const { asking, request, change, making, create } = useExercise();
  const busy = making.at === "making";
  if (!asking) return null;
  return (
    <section className="exercise-box panel" aria-label={t.exercise.title}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          create();
        }}
      >
        <label htmlFor={id}>
          {t.exercise.label}
          <textarea
            id={id}
            rows={2}
            autoFocus
            placeholder={t.exercise.placeholder}
            value={request.text}
            disabled={busy}
            onChange={(event) => change({ text: event.target.value })}
          />
        </label>
        <div className="exercise-options">
          <Choice
            label={t.exercise.count}
            value={String(request.count) as "5" | "10"}
            options={{ "5": "5", "10": "10" }}
            disabled={busy}
            onChange={(count) => change({ count: count === "5" ? 5 : 10 })}
          />
          <Choice<Level>
            label={t.exercise.level}
            value={request.level}
            options={t.exercise.levels}
            disabled={busy}
            onChange={(level) => change({ level })}
          />
          <button className="secondary" disabled={busy || request.text.trim() === ""}>
            {t.exercise.create}
          </button>
        </div>
      </form>
      {statuses && !connected && !busy && (
        <p className="muted">
          {t.exercise.ready}{" "}
          <button className="quiet" onClick={() => open(request.text.trim() ? create : undefined)}>
            {t.mentor.connectAny}
          </button>
        </p>
      )}
    </section>
  );
}
