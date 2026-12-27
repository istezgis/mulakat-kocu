/**
 * Bir vakanın çözümü: oku, cevapla, en çok iki takip sorusu, puan.
 * Ölçütler ve örnek cevap ancak cevap verildikten sonra gösterilir.
 */
import { useId, useState } from "react";
import { api, type Case, type CaseResult, type CaseTurn, type Failure, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { Busy } from "../ui";
import { Result } from "./Result";
import { SelfGrade } from "./SelfGrade";

const MAX_FOLLOW_UPS = 2;

type Stage =
  | { at: "answer" }
  | { at: "thinking" }
  | { at: "follow"; asked: string }
  | { at: "grading" }
  | { at: "stuck"; failure: Failure; retry: () => void }
  | { at: "self" }
  | { at: "result"; result: CaseResult };

type Props = {
  item: Case;
  job: number | null;
  draft: string;
  onDraft: (text: string) => void;
  onGraded: () => void;
};

export function CaseRun({ item, job, draft, onDraft, onGraded }: Props) {
  const t = useTexts();
  const { connected } = useMentor();
  const [stage, setStage] = useState<Stage>({ at: "answer" });
  const [turns, setTurns] = useState<CaseTurn[]>([]);

  const finish = (result: CaseResult) => {
    setStage({ at: "result", result });
    onGraded();
  };
  /** Mentorun adımı; hata olursa yazılan cevap durur, yeniden denenir ya da elle puanlanır. */
  const step = async (work: () => Promise<void>) => {
    try {
      await work();
    } catch (error) {
      setStage({ at: "stuck", failure: toFailure(error), retry: () => void step(work) });
    }
  };
  const grade = (all: CaseTurn[]) =>
    step(async () => {
      setStage({ at: "grading" });
      finish(await api.gradeCase(item.id, job, all));
    });
  const answer = (asked: string, text: string) => {
    const all = [...turns, { asked, answer: text }];
    setTurns(all);
    if (!connected) return setStage({ at: "self" });
    if (all.length > MAX_FOLLOW_UPS) return void grade(all);
    void step(async () => {
      setStage({ at: "thinking" });
      const next = await api.followUp(item.id, job, all);
      if (next === null) await grade(all);
      else setStage({ at: "follow", asked: next });
    });
  };
  const restart = () => {
    setTurns([]);
    onDraft("");
    setStage({ at: "answer" });
  };

  return (
    <article className="stack case">
      <header className="case-head">
        <h2 className="question">{item.title}</h2>
        <p className="muted">{t.cases.fiction}</p>
      </header>
      <section>
        <h3>{t.cases.situation}</h3>
        <p className="prose">{item.situation}</p>
      </section>
      <section>
        <h3>{t.cases.constraints}</h3>
        <ul className="bullets">
          {item.constraints.map((constraint) => (
            <li key={constraint}>{constraint}</li>
          ))}
        </ul>
      </section>
      <section>
        <h3>{t.cases.question}</h3>
        <p className="case-question">{item.question}</p>
      </section>

      {stage.at === "answer" && (
        <>
          {item.hint && (
            <details className="fold">
              <summary>{t.cases.hint}</summary>
              <p className="prose">{item.hint}</p>
            </details>
          )}
          <AnswerForm
            label={t.cases.answer}
            hint={t.cases.answerHint}
            start={draft}
            rows={9}
            onChange={onDraft}
            onSend={(text) => answer(item.question, text)}
          />
          <MentorNote />
        </>
      )}

      {turns.map((turn, index) => (
        <section key={index}>
          {index > 0 && <p className="mentor-text">{turn.asked}</p>}
          <h3>{t.cases.answer}</h3>
          <p className="given prose">{turn.answer}</p>
        </section>
      ))}

      {stage.at === "thinking" && <Busy onCancel={() => void api.cancel("case")}>{t.cases.thinking}</Busy>}
      {stage.at === "grading" && <Busy onCancel={() => void api.cancel("case")}>{t.cases.grading}</Busy>}
      {stage.at === "follow" && (
        <section>
          <h3>{t.cases.follow}</h3>
          <p className="mentor-text">{stage.asked}</p>
          <AnswerForm
            key={turns.length}
            label={t.cases.answer}
            start=""
            rows={5}
            onSend={(text) => answer(stage.asked, text)}
          />
          <button className="quiet" onClick={() => void grade(turns)}>
            {t.cases.skip}
          </button>
        </section>
      )}
      {stage.at === "stuck" && (
        <>
          <ErrorNote failure={stage.failure} onRetry={stage.retry} />
          <button className="secondary" onClick={() => setStage({ at: "self" })}>
            {t.cases.selfInstead}
          </button>
        </>
      )}
      {stage.at === "self" && <SelfGrade item={item} job={job} onGraded={finish} />}
      {stage.at === "result" && <Result result={stage.result} item={item} onAgain={restart} />}
    </article>
  );
}

function MentorNote() {
  const t = useTexts();
  const { connected, statuses, open } = useMentor();
  if (connected) return <p className="muted">{t.cases.online(t.mentor.names[connected])}</p>;
  if (!statuses) return null;
  return (
    <p className="muted">
      {t.cases.offline}{" "}
      <button className="quiet" onClick={() => open()}>
        {t.mentor.connectAny}
      </button>
    </p>
  );
}

type FormProps = {
  label: string;
  hint?: string;
  start: string;
  rows: number;
  onChange?: (text: string) => void;
  onSend: (text: string) => void;
};

function AnswerForm({ label, hint, start, rows, onChange, onSend }: FormProps) {
  const t = useTexts();
  const id = useId();
  const [text, setText] = useState(start);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        onSend(text.trim());
      }}
    >
      <label htmlFor={id}>{label}</label>
      {hint && <p className="muted">{hint}</p>}
      <textarea
        id={id}
        rows={rows}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          onChange?.(event.target.value);
        }}
      />
      <button className="primary" disabled={text.trim() === ""}>
        {t.cases.send}
      </button>
    </form>
  );
}
