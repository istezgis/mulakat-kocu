/**
 * Masadaki turu yönetir: soru göster, yanıtı gönder, geri bildirimi aç, sonrakine geç.
 * Turun sonunda aynı yerde özet gelir.
 */
import { useEffect, useState } from "react";
import { type Answer, api, type Failure, type Feedback, type Level, type Question, toFailure, type Topic } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useExercise } from "../exercise/ExerciseContext";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { ChoiceQuestion } from "./ChoiceQuestion";
import { Explanation } from "./Explanation";
import { OrderQuestion } from "./OrderQuestion";
import { RecallQuestion } from "./RecallQuestion";
import { Summary } from "./Summary";
import { whyThisQuestion } from "./why";

export type Result = { question: Question; feedback: Feedback };

type Props = {
  questions: Question[];
  topics: Topic[];
  /** Egzersiz turuysa kimliği; yanıtlar o egzersizin sonucuna da yazılır. */
  exercise: number | null;
  active: boolean;
  /** Kullanıcı tura dokundu: üstüne kendiliğinden başka tur açılmamalı. */
  onTouch: () => void;
  onAnswered: () => void;
  /** Turun sonunda, özetin altında ne yapılabileceği. Boş turda tek başına görünür. */
  end: React.ReactNode;
};

export function Quiz({ questions, topics, exercise, active, onTouch, onAnswered, end }: Props) {
  const t = useTexts();
  const [index, setIndex] = useState(0);
  const [results, setResults] = useState<Result[]>([]);
  const [picked, setPicked] = useState<string>();
  const [feedback, setFeedback] = useState<Feedback>();
  const [failure, setFailure] = useState<Failure>();
  const [sending, setSending] = useState(false);

  const question = questions[index];
  const shown = question?.id;
  useEffect(() => {
    // Yalnızca sıralamayı etkiler; kaydedilemezse çalışmayı bölmeye değmez.
    if (shown) api.questionShown(shown).catch(() => {});
  }, [shown]);

  if (!question) {
    return questions.length === 0 ? end : <Summary results={results}>{end}</Summary>;
  }

  const submit = async (answer: Answer, confident: boolean) => {
    if (sending || feedback) return;
    onTouch();
    setSending(true);
    setFailure(undefined);
    try {
      const result = await api.answer(question.id, answer, confident, exercise);
      setPicked(answer.kind === "choice" ? answer.text : undefined);
      setFeedback(result);
      setResults((now) => [...now, { question, feedback: result }]);
      onAnswered();
    } catch (error) {
      setFailure(toFailure(error));
    } finally {
      setSending(false);
    }
  };

  const next = () => {
    setFeedback(undefined);
    setIndex(index + 1);
    window.scrollTo(0, 0);
  };

  const parts = { question, feedback, active, why: whyThisQuestion(question, topics, t), onSubmit: submit };
  return (
    <div onClickCapture={onTouch} onChangeCapture={onTouch}>
      <div key={question.id} className="quiz-body">
        <div className="question-head">
          <p className="muted">
            {t.quiz.progress(question.topic, index + 1, questions.length)}
            {`, ${question.level ? t.level.of[question.level] : t.level.unknown}`}
            {question.author && `, ${t.quiz.by(question.author)}`}
          </p>
          <h2 className="question">{question.q}</h2>
          {question.wanted && <RanOut topic={question.topic} wanted={question.wanted} />}
        </div>
        {question.code && <pre tabIndex={0}>{question.code}</pre>}
        {question.kind === "choice" && <ChoiceQuestion {...parts} />}
        {question.kind === "order" && <OrderQuestion {...parts} />}
        {question.kind === "recall" && <RecallQuestion {...parts} />}
        {failure && <ErrorNote failure={failure} />}
        {feedback && (
          <Explanation
            question={question}
            feedback={feedback}
            picked={picked}
            last={index === questions.length - 1}
            onNext={next}
            onRemoved={() => {
              setResults((now) => now.filter((result) => result.question.id !== question.id));
              onAnswered();
            }}
          />
        )}
      </div>
    </div>
  );
}

/** İstenen seviyede yeni soru kalmadı. Mentor bağlıysa egzersiz kutusu bu konu ve seviyeyle açılır. */
function RanOut({ topic, wanted }: { topic: string; wanted: Level }) {
  const t = useTexts();
  const { connected } = useMentor();
  const { ask, change } = useExercise();
  return (
    <p className="muted">
      {t.level.ranOut[wanted]}{" "}
      {connected && (
        <button
          className="quiet"
          onClick={() => {
            change({ text: topic, level: wanted });
            ask(true);
            window.scrollTo(0, 0);
          }}
        >
          {t.level.askMentor[wanted]}
        </button>
      )}
    </p>
  );
}
