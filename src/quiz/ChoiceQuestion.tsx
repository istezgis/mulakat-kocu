import { useState } from "react";
import type { Answer, Feedback, Question } from "../api";
import { useTexts } from "../i18n";
import { letter, useQuestionKeys } from "./keys";
import { Submit } from "./Submit";

export type PartProps = {
  question: Question;
  feedback: Feedback | undefined;
  /** Soru ekranda mı? Başka sekmedeyken klavye kısayolları çalışmamalı. */
  active: boolean;
  /** Sorunun neden geldiği; kayıt yoksa boş. */
  why: string | undefined;
  onSubmit: (answer: Answer, confident: boolean) => Promise<void>;
};

/** En uzun şıkka göre sütun sayısı. Sayılar, 700 piksellik sütunda şıkkın bölünmediği uzunluklardır. */
function columnsOf(options: string[]): string {
  const longest = Math.max(...options.map((option) => option.length));
  if (longest <= 14 && options.length === 4) return "options four";
  return longest <= 38 ? "options two" : "options";
}

/** Çoktan seçmeli soru. Yanıttan sonra doğru şık ve senin seçimin yazıyla da belirtilir. */
export function ChoiceQuestion({ question, feedback, active, why, onSubmit }: PartProps) {
  const t = useTexts();
  const [picked, setPicked] = useState<string>();
  // A-D ya da 1-4 tuşlarıyla seçim.
  useQuestionKeys(active && !feedback, (key) => {
    const index = question.options.findIndex((_, i) => key === letter(i) || key === String(i + 1));
    if (index >= 0) setPicked(question.options[index]);
  });

  return (
    <>
      <ol className={columnsOf(question.options)} role="radiogroup" aria-label={question.q}>
        {question.options.map((option, index) => {
          const mine = picked === option;
          const right = feedback?.answer === option;
          const verdict = !feedback ? null : right ? t.quiz.rightOption : mine ? t.quiz.wrongOption : null;
          const look = !feedback ? mine && "picked" : right ? "done right" : mine ? "done wrong" : "done";
          return (
            <li key={option}>
              <label className={look || undefined}>
                <input
                  type="radio"
                  name={question.id}
                  checked={mine}
                  disabled={!!feedback}
                  onChange={() => setPicked(option)}
                />
                <span className="key" aria-hidden="true">
                  {letter(index)}
                </span>
                <span className="option-text">
                  {option}
                  {verdict && <span className="verdict">{verdict}</span>}
                </span>
              </label>
            </li>
          );
        })}
      </ol>
      {!feedback && (
        <Submit
          active={active}
          ready={picked !== undefined}
          why={why}
          onAnswer={(confident) => picked && void onSubmit({ kind: "choice", text: picked }, confident)}
        />
      )}
    </>
  );
}
