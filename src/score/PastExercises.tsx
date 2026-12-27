import type { PastExercise, Scope } from "../api";
import { useTexts } from "../i18n";

type Props = { exercises: PastExercise[]; onStart: (scope: Scope, name?: string) => void };

export function PastExercises({ exercises, onStart }: Props) {
  const t = useTexts();
  const day = new Intl.DateTimeFormat(t.locale, { dateStyle: "medium" });
  return (
    <section>
      <h2>{t.score.exercises}</h2>
      {exercises.length === 0 && <p className="muted">{t.score.noExercises}</p>}
      <ul className="lines">
        {exercises.map((exercise) => (
          <li key={exercise.id} className="past">
            <div>
              <p>
                <strong>{exercise.title}</strong>
              </p>
              <p className="muted">
                {day.format(exercise.at * 1000)}. {t.score.exercise(exercise.answered, exercise.total, exercise.correct)}
              </p>
            </div>
            <button
              className="secondary small"
              aria-label={`${exercise.title}: ${t.score.openExercise}`}
              onClick={() => onStart({ mode: "exercise", id: exercise.id }, exercise.title)}
            >
              {t.score.openExercise}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
