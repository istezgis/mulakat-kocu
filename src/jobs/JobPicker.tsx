import { useId, useState } from "react";
import type { Job } from "../api";
import { useTexts } from "../i18n";

/** Bundan çok iş varsa kalanı "N iş daha" ile açılır ve arama alanı gelir. */
const SHOWN = 8;

type Props = {
  jobs: Job[];
  selected: number | undefined;
  adding: boolean;
  onSelect: (choice: number | "new") => void;
};

/** İş adları, çip olarak. Aynı şirkette iki iş varsa ayırt edilsin diye rol de yazılır. */
export function JobPicker({ jobs, selected, adding, onSelect }: Props) {
  const t = useTexts();
  const id = useId();
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const many = jobs.length > SHOWN;
  const lower = (value: string) => value.toLocaleLowerCase(t.locale);
  const labelOf = (job: Job) => {
    if (!job.company) return job.role;
    return jobs.filter((one) => one.company === job.company).length > 1 ? `${job.company}, ${job.role}` : job.company;
  };

  const first = jobs.slice(0, SHOWN);
  const chosen = jobs.find((job) => job.id === selected);
  // Kapalıyken de seçili iş görünür kalsın.
  const folded = chosen && !first.includes(chosen) ? [...first.slice(0, -1), chosen] : first;
  const found = jobs.filter((job) => lower(`${job.company} ${job.role}`).includes(lower(text.trim())));
  const shown = many && !open ? folded : found;

  return (
    <div className="picks">
      {many && open && (
        <div className="joined">
          <input
            id={id}
            type="search"
            autoFocus
            aria-label={t.jobs.search}
            placeholder={t.jobs.search}
            value={text}
            onChange={(event) => setText(event.target.value)}
          />
        </div>
      )}
      <div className="chips" role="group" aria-label={t.jobs.title}>
        {shown.map((job) => (
          <button
            key={job.id}
            className="chip"
            title={job.role}
            aria-pressed={!adding && job.id === selected}
            onClick={() => onSelect(job.id)}
          >
            {labelOf(job)}
          </button>
        ))}
        {many && open && found.length === 0 && <p className="muted">{t.jobs.notFound}</p>}
        {many && (
          <button
            className="chip"
            aria-expanded={open}
            onClick={() => {
              setOpen(!open);
              setText("");
            }}
          >
            {open ? t.jobs.fewer : t.jobs.more(jobs.length - folded.length)}
          </button>
        )}
        <button className={adding ? "chip" : "primary small"} aria-pressed={adding} onClick={() => onSelect("new")}>
          {t.jobs.add}
        </button>
      </div>
    </div>
  );
}
