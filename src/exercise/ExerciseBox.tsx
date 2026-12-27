import { useId } from "react";
import type { Level } from "../api";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { Choice } from "../ui";
import { useExercise } from "./ExerciseContext";
import { ExerciseNotice } from "./ExerciseNotice";

/** Serbest metinle egzersiz isteme kutusu. Bugün'de ve Konular'da aynı istek durur. */
export function ExerciseBox() {
  const t = useTexts();
  const id = useId();
  const { statuses, connected, open } = useMentor();
  const { request, change, making, create } = useExercise();
  const busy = making.at === "making";
  return (
    <section className="exercise-box" aria-label={t.exercise.title}>
      <h2>{t.exercise.title}</h2>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          create();
        }}
      >
        <label htmlFor={id}>{t.exercise.label}</label>
        <textarea
          id={id}
          rows={2}
          placeholder={t.exercise.placeholder}
          value={request.text}
          disabled={busy}
          onChange={(event) => change({ text: event.target.value })}
        />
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
      <ExerciseNotice />
    </section>
  );
}
