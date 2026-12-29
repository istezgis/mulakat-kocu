/**
 * Süren prova: ekranda tek soru, altında cevap alanı. Hangi adımda olunduğunu Rust söyler;
 * her cevap kaydedilir, uygulama kapanırsa prova aynı sorudan sürer.
 */
import { useEffect, useId, useRef, useState } from "react";
import { api, type BadQuestion, type Failure, type Heard, type Rehearsal, type Settings, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { Busy, Confirm } from "../ui";
import { type Camera, useCamera } from "./camera";
import { type Film, Films } from "./Films";
import { SpokenAnswer } from "./SpokenAnswer";

type Props = {
  run: Rehearsal;
  settings: Settings;
  /** Prova sekmesi görünür mü? Başka ekrandayken süre işlemez. */
  active: boolean;
  /** Bu provanın saklanmamış video kayıtları. */
  films: Film[];
  onFilms: (films: Film[]) => void;
  onStep: (run: Rehearsal) => void;
  onLeave: () => void;
};

export function RehearsalRun({ run, settings, active, films, onFilms, onStep, onLeave }: Props) {
  const t = useTexts();
  const [grading, setGrading] = useState(false);
  const [stuck, setStuck] = useState<{ failure: Failure; retry: () => void }>();
  const { step } = run;
  // Mentor düşünürken de açık kalır; her soruda sönüp yanmasın.
  const camera = useCamera(run.setup.format === "video" && active && step.at !== "done");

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
          // Yenisi yazılan soruda eski sorunun yarım cevabı kalmasın.
          key={`${run.replies.length} ${step.asked}`}
          run={run}
          settings={settings}
          step={step}
          active={active}
          camera={camera}
          onFilm={(blob) => {
            const reply = run.replies.length;
            onFilms([...films.filter((one) => one.reply !== reply), { run: run.id, reply, asked: step.asked, blob }]);
          }}
          onReplace={(why) => go(() => api.replaceRehearsalQuestion(run.id, why)).then(after)}
          onSend={(text, seconds, heard) => go(() => api.answerRehearsal(run.id, text, seconds, heard)).then(after)}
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
      {step.at === "done" && <Films films={films} lang={run.setup.lang} onChange={onFilms} />}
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
  settings: Settings;
  step: Extract<Rehearsal["step"], { at: "ask" }>;
  active: boolean;
  camera: Camera;
  onFilm: (film: Blob) => void;
  onSend: (text: string, seconds: number, heard: Heard | null) => Promise<void>;
  onReplace: (why: BadQuestion) => Promise<void>;
};

function Answering({ run, settings, step, active, camera, onFilm, onSend, onReplace }: AnsweringProps) {
  const t = useTexts();
  const id = useId();
  const [replacing, setReplacing] = useState(false);
  // Yeni soru yazılırken süre işlemez.
  const seconds = useSeconds(active && !replacing);
  const [text, setText] = useState("");
  const [heard, setHeard] = useState<Heard | null>(null);
  const spoken = run.setup.format !== "written";
  /** Konuşma yazıya dökülünce ya da kullanıcı isteyince yazı alanı açılır. */
  const [typing, setTyping] = useState(!spoken);
  const [sending, setSending] = useState(false);
  const left = run.setup.minutes * 60 - run.spent - seconds;
  const send = async (answer: string) => {
    setSending(true);
    await onSend(answer, seconds, answer === "" ? null : heard);
    setSending(false);
  };
  const replace = async (why: BadQuestion) => {
    setReplacing(true);
    await onReplace(why);
    setReplacing(false);
  };
  const skip = (
    <button type="button" className="secondary" disabled={sending} onClick={() => void send("")}>
      {t.rehearsal.skip}
    </button>
  );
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
        <BadMark busy={sending || replacing} followUp={step.follow_up} onPick={(why) => void replace(why)} />
      </div>
      {replacing && <Busy onCancel={() => void api.cancel("rehearsal")}>{t.rehearsal.replacing}</Busy>}
      {camera.stream && <Mirror stream={camera.stream} />}
      {camera.failure && (
        <>
          <ErrorNote failure={camera.failure} onRetry={camera.retry} />
          <p className="muted">{t.voice.noCamera}</p>
        </>
      )}
      {replacing ? null : typing ? (
        <form
          className="rehearsal-answer"
          onSubmit={(event) => {
            event.preventDefault();
            void send(text.trim());
          }}
        >
          <label htmlFor={id}>{t.rehearsal.answer}</label>
          <textarea id={id} rows={8} autoFocus lang={run.setup.lang} value={text} onChange={(event) => setText(event.target.value)} />
          {heard && <p className="muted">{t.voice.check}</p>}
          <div className="row">
            <button className="primary" disabled={sending || text.trim() === ""}>
              {t.rehearsal.send}
            </button>
            {spoken && (
              <button
                type="button"
                className="secondary"
                disabled={sending}
                onClick={() => {
                  setHeard(null);
                  setText("");
                  setTyping(false);
                }}
              >
                {heard ? t.voice.redo : t.voice.speakInstead}
              </button>
            )}
            {skip}
          </div>
        </form>
      ) : (
        <SpokenAnswer
          question={step.asked}
          lang={run.setup.lang}
          settings={settings}
          active={active}
          camera={camera.stream}
          onFilm={onFilm}
          onHeard={(next) => {
            setHeard(next);
            setText(next.text);
            setTyping(true);
          }}
          onType={() => setTyping(true)}
          skip={skip}
        />
      )}
    </>
  );
}

const WHYS: BadQuestion[] = ["easy", "irrelevant", "unclear"];

/** "Bu soru kötü": neden seçilince soru değişir. */
function BadMark({ busy, followUp, onPick }: { busy: boolean; followUp: boolean; onPick: (why: BadQuestion) => void }) {
  const t = useTexts();
  const [open, setOpen] = useState(false);
  if (!open) {
    return (
      <button type="button" className="quiet" disabled={busy} onClick={() => setOpen(true)}>
        {t.rehearsal.bad}
      </button>
    );
  }
  return (
    <div className="bad-question" role="group" aria-label={t.rehearsal.badWhy}>
      <p className="muted">{followUp ? t.rehearsal.badFollowUp : t.rehearsal.badWhy}</p>
      <div className="row">
        {WHYS.map((why) => (
          <button
            key={why}
            type="button"
            className="secondary small"
            disabled={busy}
            onClick={() => {
              setOpen(false);
              onPick(why);
            }}
          >
            {t.rehearsal.whys[why]}
          </button>
        ))}
        <button type="button" className="quiet" onClick={() => setOpen(false)}>
          {t.common.cancel}
        </button>
      </div>
    </div>
  );
}

/** Kendini aynadaki gibi görür; kayıt aynalanmaz. */
function Mirror({ stream }: { stream: MediaStream }) {
  const t = useTexts();
  const video = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    if (video.current) video.current.srcObject = stream;
  }, [stream]);
  return <video ref={video} className="mirror" aria-label={t.voice.mirror} autoPlay muted playsInline />;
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
