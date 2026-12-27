/** Vakalar: hazır ya da bir işe özel senaryolar, çözme akışı ve geçmiş sonuçlar. */
import { useRef, useState } from "react";
import { api, type Case, type CaseResult, type Failure, type Job, type LevelChoice, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { CaseRun } from "../cases/CaseRun";
import { History } from "../cases/History";
import { useTexts } from "../i18n";
import { LevelPick } from "../LevelPick";
import { useLoad } from "../load";
import { useMentor } from "../mentor/MentorContext";
import { Busy } from "../ui";

type Props = {
  jobs: Job[];
  /** null: hazır vakalar. */
  job: number | null;
  /** Genel seviye; yazdırılacak vakanın başlangıç seviyesi. */
  level: LevelChoice;
  onJob: (job: number | null) => void;
  onChange: () => Promise<void>;
};

export const totalOf = (result: CaseResult) => result.marks.reduce((sum, mark) => sum + mark.points, 0);

export function Cases({ jobs, job, level: general, onJob, onChange }: Props) {
  const t = useTexts();
  const mentor = useMentor();
  const cases = useLoad(() => api.cases(job), job);
  const results = useLoad(api.caseResults);
  const [picked, setPicked] = useState<string>();
  // Yarım cevap, başka vakaya bakınca kaybolmasın.
  const drafts = useRef(new Map<string, string>());
  const [level, setLevel] = useState<LevelChoice>();
  const [writing, setWriting] = useState(false);
  const [failure, setFailure] = useState<Failure>();

  const current = cases.data?.find((one) => one.id === picked) ?? cases.data?.[0];
  const nameOf = (one: Job) => [one.company, one.role].filter(Boolean).join(", ");
  const lastOf = (one: Case) =>
    results.data?.filter((result) => result.case === one.id).sort((a, b) => b.at - a.at)[0];

  const write = async (target: number) => {
    setWriting(true);
    setFailure(undefined);
    try {
      const made = await api.createCase(target, level ?? general);
      await cases.reload();
      setPicked(made.id);
    } catch (error) {
      setFailure(toFailure(error));
    } finally {
      setWriting(false);
    }
  };
  const askCase = () => job !== null && mentor.withMentor(() => void write(job));

  return (
    <div className={picked ? "split picked" : "split"}>
      <div className="split-list">
        <h1>{t.cases.title}</h1>
        {jobs.length > 0 && (
          <label>
            {t.cases.scope}
            <select
              value={job ?? ""}
              onChange={(event) => {
                setPicked(undefined);
                onJob(event.target.value === "" ? null : Number(event.target.value));
              }}
            >
              <option value="">{t.cases.builtIn}</option>
              {jobs.map((one) => (
                <option key={one.id} value={one.id}>
                  {nameOf(one)}
                </option>
              ))}
            </select>
          </label>
        )}
        {job !== null &&
          (writing ? (
            <Busy onCancel={() => void api.cancel("case")}>{t.cases.writing}</Busy>
          ) : (
            <>
              {mentor.statuses && !mentor.connected && <p className="muted">{t.cases.writeNeedsMentor}</p>}
              <LevelPick value={level ?? general} onChange={setLevel} />
              <button className="secondary" onClick={askCase}>
                {mentor.statuses && !mentor.connected ? t.mentor.connectAny : t.cases.write}
              </button>
            </>
          ))}
        {failure && <ErrorNote failure={failure} onRetry={askCase} />}
        {cases.failure ? (
          <ErrorNote failure={cases.failure} onRetry={() => void cases.reload()} />
        ) : !cases.data ? (
          <Busy>{t.common.loading}</Busy>
        ) : cases.data.length === 0 ? (
          <p className="muted">{t.cases.empty}</p>
        ) : (
          <ul className="case-lines">
            {cases.data.map((one) => {
              const last = lastOf(one);
              return (
                <li key={one.id}>
                  <button
                    className="case-line"
                    aria-current={current?.id === one.id ? "true" : undefined}
                    onClick={() => {
                      setPicked(one.id);
                      window.scrollTo(0, 0);
                    }}
                  >
                    <strong>{one.title}</strong>
                    <span className="muted">
                      {one.author ? t.cases.by(one.author) : t.cases.readyCase}
                      {one.level && `, ${t.level.of[one.level]}`}
                      {last && `, ${t.cases.lastScore(totalOf(last), last.marks.length * 4).toLocaleLowerCase(t.locale)}`}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>

      <div className="split-detail">
        <button className="quiet split-back" onClick={() => setPicked(undefined)}>
          {t.cases.back}
        </button>
        {current && (
          <CaseRun
            key={`${job}/${current.id}`}
            item={current}
            job={job}
            draft={drafts.current.get(current.id) ?? ""}
            onDraft={(text) => drafts.current.set(current.id, text)}
            onGraded={() => {
              drafts.current.delete(current.id);
              void results.reload();
              // Vaka ölçütleri iş skoruna katılır.
              void onChange();
            }}
          />
        )}
        <History results={results} />
      </div>
    </div>
  );
}
