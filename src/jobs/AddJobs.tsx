import { useState } from "react";
import { api, type Failure, type Topic, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { FileButton } from "../ui";
import { JobForm } from "./JobForm";
import { Preview } from "./Preview";
import { usePostings } from "./usePostings";

export const DOCUMENTS = ".pdf,.docx,.txt,.md";

type Props = {
  topics: Topic[];
  onChange: () => Promise<void>;
  onAdded: (id: number, notes: string[]) => void;
};

/** İlan ekleme: dosya bırak ya da seç, metin yapıştır, elle yaz. Dosya ve metin aynı önizlemeden geçer. */
export function AddJobs({ topics, onChange, onAdded }: Props) {
  const t = useTexts();
  const postings = usePostings(t.jobs, onChange, onAdded);
  const [over, setOver] = useState(false);
  const [text, setText] = useState("");
  const [failure, setFailure] = useState<Failure>();
  // Her eklemeden sonra artar; form boş hâliyle yeniden kurulur.
  const [form, setForm] = useState(0);

  return (
    <>
      <header className="add-head">
        <h1>{t.jobs.addTitle}</h1>
        <p className="muted">{t.jobs.addHint}</p>
      </header>
      <div
        className={over ? "drop over" : "drop"}
        onDragOver={(event) => {
          event.preventDefault();
          setOver(true);
        }}
        onDragLeave={() => setOver(false)}
        onDrop={(event) => {
          event.preventDefault();
          setOver(false);
          const files = [...event.dataTransfer.files];
          if (files.length > 0) postings.read(files);
        }}
      >
        <h2>{t.jobs.drop}</h2>
        <p className="muted">{t.jobs.dropHint}</p>
        <FileButton
          label={t.jobs.pick}
          accept={`${DOCUMENTS},.json`}
          multiple
          primary={postings.rows.length === 0}
          onPick={postings.read}
        />
      </div>
      <Preview postings={postings} topics={topics} />
      <p className="muted small-text">{t.jobs.privacy}</p>

      <details className="fold">
        <summary>{t.jobs.paste}</summary>
        <form
          onSubmit={(event) => {
            event.preventDefault();
            postings.read([new File([text], t.jobs.pasteName, { type: "text/plain" })]);
            setText("");
          }}
        >
          <textarea
            aria-label={t.jobs.paste}
            rows={7}
            value={text}
            onChange={(event) => setText(event.target.value)}
          />
          <button className="secondary" disabled={text.trim() === ""}>
            {t.jobs.pasteSubmit}
          </button>
        </form>
      </details>

      <details className="fold">
        <summary>{t.jobs.manual}</summary>
        <JobForm
          key={form}
          topics={topics}
          start={{ company: "", role: "", from_posting: false, topics: [] }}
          submit={t.jobs.addManual}
          onSubmit={async (draft) => {
            setFailure(undefined);
            try {
              const added = await api.addJob(draft);
              await onChange();
              setForm((now) => now + 1);
              onAdded(added, [t.jobs.added(1)]);
            } catch (error) {
              setFailure(toFailure(error));
            }
          }}
        />
        {failure && <ErrorNote failure={failure} />}
      </details>
    </>
  );
}
