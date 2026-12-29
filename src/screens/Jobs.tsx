/** İşler: üstte iş adları, altında seçilen işin durumu ya da ilan ekleme. */
import { useState } from "react";
import type { JobReadiness, Overview, Scope } from "../api";
import { ErrorNote } from "../ErrorNote";
import { AddJobs } from "../jobs/AddJobs";
import { JobDetail } from "../jobs/JobDetail";
import { JobPicker } from "../jobs/JobPicker";
import { useCompanyFinder } from "../jobs/useCompanyFinder";
import { useRequirementReader } from "../jobs/useRequirementReader";
import type { Loaded } from "../load";

/** null: listedeki ilk iş. */
export type JobChoice = number | "new" | null;

type Props = {
  overview: Overview;
  readiness: Loaded<JobReadiness[]>;
  selected: JobChoice;
  onSelect: (choice: JobChoice) => void;
  onStart: (scope: Scope, name?: string) => void;
  onChange: () => Promise<void>;
  onSolveCase: (job: number) => void;
  onRehearse: (job: number) => void;
};

export function Jobs({ overview, readiness, selected, onSelect, onStart, onChange, onSolveCase, onRehearse }: Props) {
  const { jobs, topics } = overview;
  const reader = useRequirementReader(onChange);
  const finder = useCompanyFinder();
  const [notes, setNotes] = useState<string[]>([]);
  const adding = selected === "new" || jobs.length === 0;
  const job = adding ? undefined : (jobs.find((one) => one.id === selected) ?? jobs[0]);
  const select = (choice: JobChoice) => {
    setNotes([]);
    onSelect(choice);
    window.scrollTo(0, 0);
  };

  return (
    <>
      {jobs.length > 0 && <JobPicker jobs={jobs} selected={job?.id} adding={adding} onSelect={select} />}
      {readiness.failure && <ErrorNote failure={readiness.failure} onRetry={() => void readiness.reload()} />}
      {notes.length > 0 && (
        <div className="notice" role="status">
          {notes.map((note) => (
            <p key={note}>{note}</p>
          ))}
        </div>
      )}
      {/* Gizlenir ama kapanmaz: okunan ilanlar başka işe bakınca kaybolmasın. */}
      <div className="column stack" hidden={!adding}>
        <AddJobs
          topics={topics}
          onChange={onChange}
          onAdded={(id, added) => {
            onSelect(id);
            setNotes(added);
          }}
        />
      </div>
      {job && (
        <JobDetail
          key={job.id}
          job={job}
          topics={topics}
          readiness={readiness.data?.find((one) => one.job === job.id)}
          reader={reader}
          finder={finder}
          onStart={onStart}
          onChange={onChange}
          onRemoved={() => select(null)}
          onSolveCase={() => onSolveCase(job.id)}
          onRehearse={() => onRehearse(job.id)}
        />
      )}
    </>
  );
}
