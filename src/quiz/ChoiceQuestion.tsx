import { useState } from "react";
import type { Answer, Feedback, Question } from "../api";
import { useTexts } from "../i18n";
import { letter, Submit, useOptionKeys } from "./Submit";

export type PartProps = {
  question: Question;
  feedback: Feedback | undefined;
  onSubmit: (answer: Answer, confident: boolean) => Promise<void>;
};

/** Çoktan seçmeli soru. Yanıttan sonra her yanlış şıkkın altında mentorun gerekçesi açılır. */
export function ChoiceQuestion({ question, feedback, onSubmit }: PartProps) {
  const t = useTexts();
  const [picked, setPicked] = useState<string>();
  useOptionKeys(question.options.length, !feedback, (index) => setPicked(question.options[index]));

  return (
    <>
      <ol className="options" role="radiogroup" aria-label={question.q}>
        {question.options.map((option, index) => {
          const why = feedback?.wrong.find((wrong) => wrong.t === option)?.why;
          const right = feedback?.answer === option;
          const state = right ? "right" : feedback && picked === option ? "wrong" : "";
          return (
            <li key={option} className={state}>
              <label>
                <input
                  type="radio"
                  name={question.id}
                  checked={picked === option}
                  disabled={!!feedback}
                  onChange={() => setPicked(option)}
                />
                <span className="key" aria-hidden="true">
                  {letter(index)}
                </span>
                <span>{option}</span>
              </label>
              {/* Kutu hep yerinde durur, yalnızca yüksekliği açılır; böylece geçiş yumuşak olur. */}
              <div className={why ? "reveal open" : "reveal"}>
                <p className="annotation">{why}</p>
              </div>
            </li>
          );
        })}
      </ol>
      {!feedback && (
        <Submit
          keys={`${t.quiz.pickKeys(letter(question.options.length - 1))}, ${t.quiz.submitKeys}`}
          ready={picked !== undefined}
          onAnswer={(confident) => picked && void onSubmit({ kind: "choice", text: picked }, confident)}
        />
      )}
    </>
  );
}
