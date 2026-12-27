import { api, type Requirement } from "../api";
import { useTexts } from "../i18n";
import { Confirm } from "../ui";
import type { Act } from "./JobDetail";

/** Dil, diploma, çalışma yeri gibi quizle ölçülemeyen şartlar. Kullanıcı kendisi işaretler. */
export function OtherRequirements({ others, act }: { others: Requirement[]; act: Act }) {
  const t = useTexts();
  if (others.length === 0) return null;
  return (
    <section>
      <h2>{t.jobs.others}</h2>
      <p className="muted">{t.jobs.othersHint}</p>
      <ul className="lines">
        {others.map((requirement) => {
          // Seçili düğmeye yeniden basmak işareti kaldırır.
          const mark = (met: boolean) =>
            void act(() => api.updateRequirement({ ...requirement, met: requirement.met === met ? null : met }));
          return (
            <li key={requirement.id} className="other">
              <div>
                <p>
                  {requirement.text}
                  <span className="muted">, {t.jobs.need[requirement.need].toLocaleLowerCase(t.locale)}</span>
                </p>
                <p className="muted small-text">{requirement.quote}</p>
              </div>
              <div className="row">
                <div className="toggle" role="group" aria-label={requirement.text}>
                  <button aria-pressed={requirement.met === true} onClick={() => mark(true)}>
                    {t.jobs.met}
                  </button>
                  <button aria-pressed={requirement.met === false} onClick={() => mark(false)}>
                    {t.jobs.unmet}
                  </button>
                </div>
                <Confirm
                  label={t.common.remove}
                  name={`${requirement.text}: ${t.common.remove}`}
                  question={t.jobs.removeRequirementAsk}
                  onConfirm={() => void act(() => api.removeRequirement(requirement.id))}
                />
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
