/** Sınav: sorular tek tek gelir, doğrular en sonda gerekçesiyle açılır. */
import { useEffect, useRef, useState } from "react";
import { api, type ExamResult, type Failure, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useLoad } from "../load";
import { inline, Prose } from "../Prose";
import { Busy } from "../ui";
import { Ask } from "./Ask";

type Props = {
  id: string;
  title: string;
  active: boolean;
  onGraded: () => void;
  onLeave: () => void;
};

export function Exam({ id, title, active, onGraded, onLeave }: Props) {
  const t = useTexts();
  const exam = useLoad(async () => {
    const [questions, saved] = await Promise.all([api.courseExam(id), api.coursePlace(id)]);
    const before = readDraft(saved);
    // İçerik değişmişse artık olmayan soru ve şıklar düşer.
    const kept = questions.filter((one) => one.options.includes(before[one.id] ?? ""));
    setAnswers(Object.fromEntries(kept.map((one) => [one.id, before[one.id]!])));
    // Yanıtlananlar öne alınır, sınav ilk boş sorudan sürer.
    const left = questions.filter((one) => !kept.includes(one));
    setAt(Math.min(kept.length, questions.length - 1));
    return [...kept, ...left];
  }, id);
  const [at, setAt] = useState(0);
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const [result, setResult] = useState<ExamResult>();
  const [failure, setFailure] = useState<Failure>();
  const busy = useRef(false);
  // Yeni motorlarda `scrollTo` söz döndürür; etkiden dışarı verilmez.
  useEffect(() => {
    window.scrollTo(0, 0);
  }, [at, result]);

  if (!exam.data) {
    return exam.failure ? (
      <ErrorNote failure={exam.failure} onRetry={() => void exam.reload()} />
    ) : (
      <Busy>{t.common.loading}</Busy>
    );
  }
  if (result) return <Result title={title} result={result} onLeave={onLeave} />;

  const questions = exam.data;
  const question = questions[at]!;
  const picked = answers[question.id];
  const last = at === questions.length - 1;
  const pick = (option: string) => {
    const next = { ...answers, [question.id]: option };
    setAnswers(next);
    // Yer yazılamazsa sınav yine sürer, yalnızca ara verilince baştan başlar.
    api.saveCoursePlace(id, JSON.stringify(next)).catch(() => {});
  };
  const forward = async () => {
    if (!picked || busy.current) return;
    if (!last) return setAt(at + 1);
    busy.current = true;
    setFailure(undefined);
    try {
      setResult(await api.gradeCourseExam(id, questions.map((one) => [one.id, answers[one.id]!])));
      onGraded();
    } catch (error) {
      setFailure(toFailure(error));
    } finally {
      busy.current = false;
    }
  };
  return (
    <div className="lesson column">
      <div className="lesson-head">
        <p className="muted">
          {title}, {t.courses.examPlace(at + 1, questions.length).toLocaleLowerCase(t.locale)}
        </p>
        <button className="quiet" onClick={onLeave}>
          {t.courses.leave}
        </button>
      </div>
      <div className="quiz-body">
        <Ask
          key={question.id}
          question={question}
          picked={picked}
          onPick={pick}
          active={active}
          onEnter={() => void forward()}
        />
        {failure && <ErrorNote failure={failure} onRetry={() => void forward()} />}
        <div className="row">
          <button className="primary" disabled={!picked} onClick={() => void forward()}>
            {last ? t.courses.finish : t.courses.forward}
          </button>
          {at > 0 && (
            <button className="secondary" onClick={() => setAt(at - 1)}>
              {t.courses.previous}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

function readDraft(saved: string | null): Record<string, string> {
  try {
    return (saved && (JSON.parse(saved) as Record<string, string>)) || {};
  } catch {
    return {};
  }
}

function Result({ title, result, onLeave }: { title: string; result: ExamResult; onLeave: () => void }) {
  const t = useTexts();
  // Önce yanlışlar: okunması gereken onlar.
  const items = [...result.items].sort((a, b) => Number(a.correct) - Number(b.correct));
  return (
    <div className="lesson column">
      <div className="question-head" role="status">
        <p className="muted">{title}</p>
        <h1>{t.courses.result(result.correct, result.total)}</h1>
        <p>{result.passed ? t.courses.pass : t.courses.fail}</p>
      </div>
      <ul className="exam-items">
        {items.map((item) => (
          <li key={item.id} className="panel">
            <h3>{inline(item.q)}</h3>
            {!item.correct && (
              <div>
                <p className="bad">
                  {t.courses.yours} {inline(item.picked)}
                </p>
                {item.why && <p>{inline(item.why)}</p>}
              </div>
            )}
            <p>
              <strong>{t.courses.correct}</strong> {inline(item.answer)}
            </p>
            <Prose text={item.explain} />
          </li>
        ))}
      </ul>
      <div className="row">
        <button className="primary" onClick={onLeave}>
          {t.courses.toList}
        </button>
      </div>
    </div>
  );
}
