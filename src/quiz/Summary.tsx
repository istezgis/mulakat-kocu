import { useTexts } from "../i18n";
import type { Result } from "./Quiz";

type Props = { results: Result[]; onAgain: () => void };

/** Tur sonu. Puanı kutlamak yerine, zorlanılan sorulardan akılda kalması gerekeni yineler. */
export function Summary({ results, onAgain }: Props) {
  const t = useTexts();
  const right = results.filter((result) => result.feedback.correct).length;
  const learn = results.filter((result) => result.feedback.outcome !== "solid");
  return (
    <div className="summary">
      <h2 className="question">{t.summary.title(right, results.length)}</h2>
      {learn.length === 0 ? (
        <p>{t.summary.perfect}</p>
      ) : (
        <section>
          <h3>{t.summary.learn}</h3>
          <ul className="lines">
            {learn.map(({ question, feedback }) => (
              <li key={question.id}>
                <h4>{question.q}</h4>
                <p className="muted">{feedback.explain}</p>
              </li>
            ))}
          </ul>
        </section>
      )}
      <button className="primary" autoFocus onClick={onAgain}>
        {t.summary.more}
      </button>
    </div>
  );
}
