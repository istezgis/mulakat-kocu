/**
 * Süren prova: ekranda tek soru, altında cevap alanı. Hangi adımda olunduğunu Rust söyler;
 * her cevap kaydedilir, uygulama kapanırsa prova aynı sorudan sürer.
 */
import { useEffect, useId, useRef, useState } from "react";
import { api, type Failure, type Rehearsal, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { Busy, Confirm } from "../ui";

type Props = {
  run: Rehearsal;
  /** Prova sekmesi görünür mü? Başka ekrandayken süre işlemez. */
  active: boolean;
  onStep: (run: Rehearsal) => void;
  onLeave: () => void;
};

export function RehearsalRun({ run, active, onStep, onLeave }: Props) {
  const t = useTexts();
  const [grading, setGrading] = useState(false);
  const [stuck, setStuck] = useState<{ failure: Failure; retry: () => void }>();
  const { step } = run;

  /** Bir adım: başaramazsa kayıt olduğu yerde kalır, aynı adım yeniden denenir. */
  const go = async (work: () => Promise<Rehearsal>, again?: () => void): Promise<Rehearsal | undefined> => {
    setStuck(undefined);
    try {
      const next = await work();
      onStep(next);
      return next;
    } catch (error) {
      setStuck({ failure: toFailure(error), retry: again ?? (() => void go(work).then(after)) });
      return undefined;
    }
  };
  const grade = async () => {
    setGrading(true);
    await go(() => api.gradeRehearsal(run.id), () => void grade());
    setGrading(false);
  };
  /** Son cevaptan sonra değerlendirme kendiliğinden başlar. */
  const after = (next: Rehearsal | undefined) => {
    if (next?.step.at === "done" && !next.report && hasAnswer(next)) void grade();
  };

  // Yeni cevap da yarım kalmış prova da buradan sürer.
  const deciding = step.at === "deciding";
  const asked = useRef(-1);
  useEffect(() => {
    if (!deciding || asked.current === run.replies.length) return;
    asked.current = run.replies.length;
    void go(() => api.followUpRehearsal(run.id, false)).then(after);
  });

  return (
    <div className="column rehearsal">
      {step.at === "ask" && (
        <Answering
          key={run.replies.length}
          run={run}
          step={step}
          active={active}
          onSend={(text, seconds) => go(() => api.answerRehearsal(run.id, text, seconds, null)).then(after)}
        />
      )}
      {deciding && !stuck && <Busy onCancel={() => void api.cancel("rehearsal")}>{t.rehearsal.deciding}</Busy>}
      {step.at === "done" && (
        <>
          <h1>{t.rehearsal.ready}</h1>
          {grading && !stuck ? (
            <Busy onCancel={() => void api.cancel("rehearsal")}>{t.rehearsal.grading}</Busy>
          ) : !hasAnswer(run) ? (
            <p>{t.rehearsal.nothing}</p>
          ) : (
            !stuck && (
              <button className="primary" onClick={() => void grade()}>
                {t.rehearsal.grade}
              </button>
            )
          )}
        </>
      )}
      {stuck && <ErrorNote failure={stuck.failure} onRetry={stuck.retry} />}
      {stuck && deciding && (
        <button className="secondary" onClick={() => void go(() => api.followUpRehearsal(run.id, true)).then(after)}>
          {t.rehearsal.goOn}
        </button>
      )}
      <div className="rehearsal-foot">
        {step.at !== "done" && (
          <Confirm
            label={t.rehearsal.end}
            question={t.rehearsal.endAsk}
            onConfirm={() => void go(() => api.endRehearsal(run.id)).then(after)}
          />
        )}
        <button className="quiet" onClick={onLeave}>
          {t.rehearsal.leave}
        </button>
      </div>
    </div>
  );
}

const hasAnswer = (run: Rehearsal) => run.replies.some((reply) => reply.text !== "");

type AnsweringProps = {
  run: Rehearsal;
  step: Extract<Rehearsal["step"], { at: "ask" }>;
  active: boolean;
  onSend: (text: string, seconds: number) => Promise<void>;
};

function Answering({ run, step, active, onSend }: AnsweringProps) {
  const t = useTexts();
  const id = useId();
  const seconds = useSeconds(active);
  const [text, setText] = useState("");
  const [sending, setSending] = useState(false);
  const left = run.setup.minutes * 60 - run.spent - seconds;
  const send = async (answer: string) => {
    setSending(true);
    await onSend(answer, seconds);
    setSending(false);
  };
  return (
    <>
      <p className="muted">
        {t.rehearsal.progress(step.number, step.total)}, {left > 0 ? t.rehearsal.left(Math.floor(left / 60)) : t.rehearsal.timeUp}
      </p>
      <div className="question-head">
        {step.follow_up && <p className="mentor-text">{t.rehearsal.followUp}</p>}
        {/* Soru provanın dilinde; ekran okuyucu doğru dille okusun. */}
        <h1 className="question" lang={run.setup.lang}>
          {step.asked}
        </h1>
      </div>
      <form
        className="rehearsal-answer"
        onSubmit={(event) => {
          event.preventDefault();
          void send(text.trim());
        }}
      >
        <label htmlFor={id}>{t.rehearsal.answer}</label>
        <textarea id={id} rows={8} autoFocus lang={run.setup.lang} value={text} onChange={(event) => setText(event.target.value)} />
        <div className="row">
          <button className="primary" disabled={sending || text.trim() === ""}>
            {t.rehearsal.send}
          </button>
          <button type="button" className="secondary" disabled={sending} onClick={() => void send("")}>
            {t.rehearsal.skip}
          </button>
        </div>
      </form>
    </>
  );
}

/** Ekran görünürken geçen saniye. */
function useSeconds(active: boolean): number {
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    if (!active) return;
    const timer = setInterval(() => {
      if (document.visibilityState === "visible") setSeconds((now) => now + 1);
    }, 1000);
    return () => clearInterval(timer);
  }, [active]);
  return seconds;
}
