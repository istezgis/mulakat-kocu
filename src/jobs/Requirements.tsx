import { useState } from "react";
import { api, type Job, type JobReadiness, type RequirementRow, type Scope, type Topic } from "../api";
import { ErrorNote } from "../ErrorNote";
import { areaOf } from "../areas";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { AreaMark, Busy, Confirm, ScoreText } from "../ui";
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

/** Ön şartlar: ilandan çıkarılmış ya da çıkarılmadıysa işin konularından gelen satırlar. */
export function Requirements({ job, topics, readiness, reader, act, onStart }: Props) {
  const t = useTexts();
  const rows = readiness?.rows ?? [];
  const extracted = rows.some((row) => row.requirement) || (readiness?.others.length ?? 0) > 0;
  const nameOf = (row: RequirementRow) => topics.find((topic) => topic.id === row.topic)?.name ?? row.text;
  return (
    <section>
      <h3>{t.jobs.requirements}</h3>
      {rows.length === 0 && <p className="muted">{t.jobs.noRequirements}</p>}
      {rows.length > 0 && !extracted && <p className="muted">{t.jobs.fromTopics}</p>}
      <ul className="requirements">
        {rows.map((row) => (
          <Row
            key={row.requirement?.id ?? row.topic}
            row={row}
            topics={topics}
            act={act}
            onStudy={() => onStart({ mode: "topics", ids: [row.topic] }, nameOf(row))}
          />
        ))}
      </ul>
      <ReadRequirements job={job} extracted={extracted} reader={reader} />
    </section>
  );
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

type RowProps = { row: RequirementRow; topics: Topic[]; act: Act; onStudy: () => void };

function Row({ row, topics, act, onStudy }: RowProps) {
  const t = useTexts();
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState(false);
  const { requirement } = row;
  const measured = row.score === null ? t.jobs.partial : t.jobs.measured;
  return (
    <li className="requirement">
      <button className="requirement-text" aria-expanded={open} onClick={() => setOpen(!open)}>
        <AreaMark area={areaOf(row.topic)} />
        <span>
          {row.text}
          {requirement?.years != null && <span className="muted">, {t.jobs.yearsOf(requirement.years)}</span>}
        </span>
      </button>
      <span className={row.need === "must" ? "need must" : "need"}>{t.jobs.need[row.need]}</span>
      <ScoreText score={row.score} />
      <button className="secondary small" aria-label={`${row.text}: ${t.common.study}`} onClick={onStudy}>
        {t.common.study}
      </button>
      <p className="requirement-meta muted">
        {row.state !== "unmeasured" && `${t.jobs.state[row.state]}. `}
        {measured(row.answered, row.case_marks)}
      </p>
      {open && !requirement && <p className="requirement-more muted">{t.jobs.noQuote}</p>}
      {open && requirement && (
        <div className="requirement-more">
          <p className="muted">{t.jobs.quote}</p>
          <blockquote>{requirement.quote}</blockquote>
          {editing ? (
            <RequirementForm
              requirement={requirement}
              topics={topics}
              onCancel={() => setEditing(false)}
              onSave={async (next) => {
                if (await act(() => api.updateRequirement(next))) setEditing(false);
              }}
            />
          ) : (
            <div className="row">
              <button className="quiet" onClick={() => setEditing(true)}>
                {t.common.edit}
              </button>
              <Confirm
                label={t.common.remove}
                question={t.jobs.removeRequirementAsk}
                onConfirm={() => void act(() => api.removeRequirement(requirement.id))}
              />
            </div>
          )}
        </div>
      )}
    </li>
  );
}
