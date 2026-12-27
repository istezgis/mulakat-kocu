import { useTexts } from "../i18n";
import type { Result } from "./Quiz";

type Props = { results: Result[]; onAgain: () => void; onLeave: () => void };

/** Tur sonu. Puanı kutlamak yerine, zorlanılan sorulardan akılda kalması gerekeni yineler. */
export function Summary({ results, onAgain, onLeave }: Props) {
  const t = useTexts();
  const right = results.filter((result) => result.feedback.correct).length;
  const learn = results.filter((result) => result.feedback.outcome !== "solid");
  return (
    <main className="quiz">
      <h1>{t.summary.title(right, results.length)}</h1>
      {learn.length === 0 ? (
        <p>{t.summary.perfect}</p>
      ) : (
        <section>
          <h2>{t.summary.learn}</h2>
          <ul className="learned">
            {learn.map(({ question, feedback }) => (
              <li key={question.id}>
                <p>{question.q}</p>
                <p className="annotation">{feedback.explain}</p>
              </li>
            ))}
          </ul>
        </section>
      )}
      <div className="row">
        <button className="primary" autoFocus onClick={onAgain}>
          {t.summary.more}
        </button>
        <button className="secondary" onClick={onLeave}>
          {t.summary.done}
        </button>
      </div>
    </main>
  );
}
