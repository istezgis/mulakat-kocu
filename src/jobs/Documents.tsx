import { useState } from "react";
import { api, type Failure, type Job, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { Busy, Confirm, FileButton } from "../ui";
import { DOCUMENTS } from "./AddJobs";
import type { Act } from "./JobDetail";

/** İşe bağlı belgeler. Birden çok dosyada her hata kendi dosya adıyla görünür. */
export function Documents({ job, act }: { job: Job; act: Act }) {
  const t = useTexts();
  const [adding, setAdding] = useState(false);
  const [note, setNote] = useState("");
  const [failed, setFailed] = useState<{ name: string; failure: Failure }[]>([]);

  const attach = async (files: File[]) => {
    setAdding(true);
    setNote("");
    setFailed([]);
    let topics: number | undefined;
    for (const file of files) {
      try {
        topics = (topics ?? 0) + (await api.attachDocument(job.id, file));
      } catch (error) {
        setFailed((now) => [...now, { name: file.name, failure: toFailure(error) }]);
      }
    }
    if (topics !== undefined) {
      setNote(t.jobs.newTopics(topics));
      // Belge zaten kaydedildi; yalnızca ekran tazelenir.
      await act(async () => {});
    }
    setAdding(false);
  };

  return (
    <section>
      <div className="spread">
        <h3>{t.jobs.documents}</h3>
        <FileButton
          label={t.jobs.addDocument}
          accept={DOCUMENTS}
          multiple
          disabled={adding}
          onPick={(files) => void attach(files)}
        />
      </div>
      {job.documents.length === 0 && !adding && <p className="muted">{t.jobs.noDocuments}</p>}
      <ul className="lines">
        {job.documents.map((document) => (
          <li key={document.id} className="document">
            <button
              className="quiet breakable"
              aria-label={t.jobs.openDocument(document.name)}
              onClick={() => void act(() => api.openDocument(document.id))}
            >
              {document.name}
            </button>
            <span className="muted">{size(document.bytes, t.locale)}</span>
            <Confirm
              label={t.jobs.unlink}
              name={t.jobs.removeDocument(document.name)}
              question={t.jobs.removeDocumentAsk(document.name)}
              onConfirm={() => void act(() => api.removeDocument(document.id))}
            />
          </li>
        ))}
      </ul>
      {adding && <Busy>{t.jobs.addingDocument}</Busy>}
      {note && <p role="status">{note}</p>}
      {failed.map(({ name, failure }, index) => (
        <div key={index}>
          <strong className="breakable">{name}</strong>
          <ErrorNote failure={failure} />
        </div>
      ))}
      <p className="muted small-text">{t.jobs.privacy}</p>
    </section>
  );
}

function size(bytes: number, locale: string): string {
  const large = bytes >= 1024 * 1024;
  const value = bytes / (large ? 1024 * 1024 : 1024);
  const format = { style: "unit", unit: large ? "megabyte" : "kilobyte", maximumFractionDigits: value < 10 ? 1 : 0 };
  return new Intl.NumberFormat(locale, format as Intl.NumberFormatOptions).format(value);
}
