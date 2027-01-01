/** Eğitimlerdeki çoktan seçmeli soru ve yanıtın açıklaması. */
import type { CourseQuestion, Verdict } from "../api";
import { useTexts } from "../i18n";
import { inline, Prose } from "../Prose";
import { letter, useQuestionKeys } from "../quiz/keys";

type Props = {
  question: CourseQuestion;
  picked: string | undefined;
  onPick: (option: string) => void;
  /** Sınavda yanıt en sona kalır. */
  verdict?: Verdict;
  active: boolean;
  /** Enter. */
  onEnter: () => void;
};

export function Ask({ question, picked, onPick, verdict, active, onEnter }: Props) {
  const t = useTexts();
  useQuestionKeys(active && !verdict, (key, event) => {
    if (key === "ENTER") {
      event.preventDefault();
      onEnter();
      return;
    }
    const option = question.options.find((_, i) => key === letter(i) || key === String(i + 1));
    if (option !== undefined) onPick(option);
  });
  return (
    <>
      <h2 className="course-question">{inline(question.q)}</h2>
      {question.code && <pre tabIndex={0}>{question.code}</pre>}
      <ol className="options" role="radiogroup" aria-label={question.q}>
        {question.options.map((option, index) => {
          const mine = picked === option;
          const right = verdict?.answer === option;
          const note = !verdict ? null : right ? t.quiz.rightOption : mine ? t.quiz.wrongOption : null;
          const look = !verdict ? mine && "picked" : right ? "done right" : mine ? "done wrong" : "done";
          return (
            <li key={option}>
              <label className={look || undefined}>
                <input type="radio" name={question.id} checked={mine} disabled={!!verdict} onChange={() => onPick(option)} />
                <span className="key" aria-hidden="true">
                  {letter(index)}
                </span>
                <span className="option-text">
                  {inline(option)}
                  {note && <span className="verdict">{note}</span>}
                </span>
              </label>
            </li>
          );
        })}
      </ol>
    </>
  );
}

export function Why({ verdict }: { verdict: Verdict }) {
  const t = useTexts();
  return (
    <section className="panel" role="status">
      <h3 className={verdict.correct ? undefined : "bad"}>{verdict.correct ? t.courses.right : t.courses.wrong}</h3>
      {verdict.why && <Prose text={verdict.why} />}
      <Prose text={verdict.explain} />
    </section>
  );
}
