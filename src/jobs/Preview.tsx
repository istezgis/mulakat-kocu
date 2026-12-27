import type { Topic } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { Busy, TopicName } from "../ui";
import type { Postings, Row, Source } from "./usePostings";

/** Okunan ilanların önizlemesi: dosya dosya durum, düzeltilebilir satırlar ve tek onay. */
export function Preview({ postings, topics }: { postings: Postings; topics: Topic[] }) {
  const t = useTexts();
  const { sources, rows, reading, saving, cancel, confirm, clear } = postings;
  if (sources.length === 0) return null;
  const complete = rows.every((row) => row.draft.role.trim() !== "");
  return (
    <section className="preview" aria-label={t.jobs.preview}>
      <div className="spread">
        <h2>{t.jobs.preview}</h2>
        {!reading && (
          <button className="quiet" disabled={saving} onClick={clear}>
            {t.jobs.discard}
          </button>
        )}
      </div>
      {rows.length > 0 && <p className="muted">{t.jobs.previewHint}</p>}
      <ul className="lines">
        {sources.map((source) => (
          <li key={source.key}>
            <SourceState source={source} postings={postings} />
            <ul>
              {rows
                .filter((row) => row.source === source.key)
                .map((row) => (
                  <DraftRow key={row.key} row={row} topics={topics} postings={postings} />
                ))}
            </ul>
          </li>
        ))}
      </ul>
      {reading && <Busy onCancel={cancel}>{t.jobs.reading}</Busy>}
      {rows.length > 0 && (
        <button className="primary" disabled={reading || saving || !complete} onClick={() => void confirm()}>
          {t.jobs.confirm(rows.length)}
        </button>
      )}
    </section>
  );
}

function SourceState({ source, postings }: { source: Source; postings: Postings }) {
  const t = useTexts();
  const mentor = useMentor();
  const state = {
    waiting: t.jobs.waiting,
    reading: t.jobs.reading,
    read: source.state === "read" ? t.jobs.found(source.found) : "",
    failed: "",
  }[source.state];
  return (
    <div className="source">
      <p className="spread">
        <strong className="breakable">{source.file.name}</strong>
        <span className="muted">{state}</span>
      </p>
      {source.state === "failed" && <ErrorNote failure={source.failure} onRetry={() => postings.readAgain(source)} />}
      {source.state === "read" && source.found === 0 && <p>{t.jobs.foundNone}</p>}
      {source.state === "read" && source.by === "words" && (
        <p className="muted">
          {t.jobs.byWords}{" "}
          {!mentor.connected && (
            <button className="quiet" onClick={() => mentor.open(() => postings.readAgain(source))}>
              {t.jobs.readAgain}
            </button>
          )}
        </p>
      )}
    </div>
  );
}

function DraftRow({ row, topics, postings }: { row: Row; topics: Topic[]; postings: Postings }) {
  const t = useTexts();
  const { company, role, topics: ids } = row.draft;
  const nameOf = (id: string) => topics.find((topic) => topic.id === id)?.name ?? id;
  return (
    <li className="draft">
      <div className="draft-fields">
        <label>
          {t.jobs.company}
          <input
            type="text"
            value={company}
            onChange={(event) => postings.change(row.key, { company: event.target.value })}
          />
        </label>
        <label>
          {t.jobs.role}
          <input
            type="text"
            value={role}
            aria-invalid={role.trim() === ""}
            onChange={(event) => postings.change(row.key, { role: event.target.value })}
          />
        </label>
        <button
          className="secondary small"
          aria-label={`${company} ${role}: ${t.jobs.drop1}`}
          onClick={() => postings.drop(row.key)}
        >
          {t.jobs.unlink}
        </button>
      </div>
      {role.trim() === "" && <p className="bad">{t.jobs.roleNeeded}</p>}
      {ids.length > 0 ? (
        <ul className="topic-list" aria-label={t.jobs.topics}>
          {ids.map((id) => (
            <li key={id}>
              <TopicName id={id} name={nameOf(id)} />
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted">{t.jobs.noTopics}</p>
      )}
      {row.failure && <ErrorNote failure={row.failure} />}
    </li>
  );
}
