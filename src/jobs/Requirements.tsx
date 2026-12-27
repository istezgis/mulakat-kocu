import { useState } from "react";
import { api, type Job, type JobReadiness, type RequirementRow, type Scope, type Topic } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { Busy, Confirm, GROUPS } from "../ui";
import type { Act } from "./JobDetail";
import { RequirementForm } from "./RequirementForm";
import type { RequirementReader } from "./useRequirementReader";

type Props = {
  job: Job;
  topics: Topic[];
  readiness: JobReadiness | undefined;
  reader: RequirementReader;
  act: Act;
  onStart: (scope: Scope, name?: string) => void;
};

const keyOf = (row: RequirementRow) => row.requirement?.id ?? row.topic;

/**
 * Ön şartlar: ölçülenler durumuna göre üç sütunda, ölçülmeyenler altında yazıyla.
 * İlandan çıkarılmadıysa satırlar işin konularından gelir.
 */
export function Requirements({ job, topics, readiness, reader, act, onStart }: Props) {
  const t = useTexts();
  const [open, setOpen] = useState<number | string>();
  const rows = readiness?.rows ?? [];
  const extracted = rows.some((row) => row.requirement) || (readiness?.others.length ?? 0) > 0;
  const nameOf = (row: RequirementRow) => topics.find((topic) => topic.id === row.topic)?.name ?? row.text;
  const toggle = (row: RequirementRow) => setOpen(open === keyOf(row) ? undefined : keyOf(row));
  const more = (row: RequirementRow) => (
    <More
      row={row}
      topics={topics}
      act={act}
      onStudy={() => onStart({ mode: "topics", ids: [row.topic] }, nameOf(row))}
    />
  );
  const unmeasured = rows.filter((row) => row.state === "unmeasured");
  const opened = unmeasured.find((row) => keyOf(row) === open);

  return (
    <>
      {rows.length === 0 && <p className="muted">{t.jobs.noRequirements}</p>}
      {unmeasured.length < rows.length && (
        <div className="groups">
          {GROUPS.map((state) => {
            const mine = rows.filter((row) => row.state === state);
            return (
              <section key={state} className={`group ${state}`} aria-label={t.states[state]}>
                <h2>{t.states[state]}</h2>
                {mine.length === 0 && <p>{t.topics.emptyGroup}</p>}
                <ul className="cards">
                  {mine.map((row) => (
                    <li key={keyOf(row)} className="card">
                      <button aria-expanded={open === keyOf(row)} onClick={() => toggle(row)}>
                        <span>{row.text}</span>
                        <span className="muted">{describe(row, t)}</span>
                      </button>
                      {open === keyOf(row) && more(row)}
                    </li>
                  ))}
                </ul>
              </section>
            );
          })}
        </div>
      )}
      {unmeasured.length > 0 && (
        <section className="unmeasured">
          <p>
            <span className="muted">{t.jobs.unmeasured}</span>{" "}
            {unmeasured.map((row, index) => (
              <span key={keyOf(row)}>
                <button className="quiet" aria-expanded={open === keyOf(row)} onClick={() => toggle(row)}>
                  {row.text}
                </button>
                {index < unmeasured.length - 1 && ", "}
              </span>
            ))}
          </p>
          {opened && (
            <div key={keyOf(opened)} className="card">
              <button aria-expanded onClick={() => toggle(opened)}>
                <span>{opened.text}</span>
                <span className="muted">{describe(opened, t)}</span>
              </button>
              {more(opened)}
            </div>
          )}
        </section>
      )}
      <section>
        {rows.length > 0 && !extracted && <p className="muted">{t.jobs.fromTopics}</p>}
        <ReadRequirements job={job} extracted={extracted} reader={reader} />
      </section>
    </>
  );
}

/** "Zorunlu, %38" */
function describe({ need, score, requirement }: RequirementRow, t: ReturnType<typeof useTexts>) {
  return [
    t.jobs.need[need],
    score !== null && t.common.percent(score),
    requirement?.years != null && t.jobs.yearsOf(requirement.years),
  ]
    .filter(Boolean)
    .join(", ");
}

function ReadRequirements({ job, extracted, reader }: { job: Job; extracted: boolean; reader: RequirementReader }) {
  const t = useTexts();
  const { connected, statuses, withMentor } = useMentor();
  const failure = reader.failed?.job === job.id ? reader.failed.failure : undefined;
  const read = () => withMentor(() => void reader.read(job.id));
  if (job.documents.length === 0) return <p className="muted">{t.jobs.needsDocument}</p>;
  if (reader.reading === job.id) return <Busy onCancel={reader.cancel}>{t.jobs.readingRequirements}</Busy>;
  return (
    <>
      {failure && <ErrorNote failure={failure} onRetry={read} />}
      {statuses && !connected ? (
        <p className="row">
          <span className="muted">{t.jobs.needsMentor}</span>
          <button className="secondary small" onClick={read}>
            {t.mentor.connectAny}
          </button>
        </p>
      ) : extracted ? (
        <Confirm
          label={t.jobs.readRequirementsAgain}
          question={t.jobs.replaceAsk}
          action={t.jobs.replace}
          onConfirm={read}
        />
      ) : (
        <button className="secondary" disabled={!connected || reader.reading !== undefined} onClick={read}>
          {t.jobs.readRequirements}
        </button>
      )}
    </>
  );
}

type MoreProps = { row: RequirementRow; topics: Topic[]; act: Act; onStudy: () => void };

/** Karta basınca: ilandaki dayanak cümle, neyle ölçüldüğü ve düzeltme. */
function More({ row, topics, act, onStudy }: MoreProps) {
  const t = useTexts();
  const [editing, setEditing] = useState(false);
  const { requirement } = row;
  if (requirement && editing) {
    return (
      <div className="card-more">
        <RequirementForm
          requirement={requirement}
          topics={topics}
          onCancel={() => setEditing(false)}
          onSave={async (next) => {
            if (await act(() => api.updateRequirement(next))) setEditing(false);
          }}
        />
      </div>
    );
  }
  const measured = row.score === null ? t.jobs.partial : t.jobs.measured;
  return (
    <div className="card-more">
      {requirement ? <blockquote>{requirement.quote}</blockquote> : <p>{t.jobs.noQuote}</p>}
      <p className="muted">{measured(row.answered, row.case_marks)}</p>
      <div className="row">
        <button className="secondary small" aria-label={`${row.text}: ${t.common.study}`} onClick={onStudy}>
          {t.common.study}
        </button>
        {requirement && (
          <>
            <button className="quiet" onClick={() => setEditing(true)}>
              {t.common.edit}
            </button>
            <Confirm
              label={t.common.remove}
              question={t.jobs.removeRequirementAsk}
              onConfirm={() => void act(() => api.removeRequirement(requirement.id))}
            />
          </>
        )}
      </div>
    </div>
  );
}
