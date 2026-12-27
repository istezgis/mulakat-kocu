import { useState } from "react";
import type { JobDraft, Topic } from "../api";
import { byArea } from "../areas";
import { useTexts } from "../i18n";
import { AreaMark } from "../ui";

type Props = {
  topics: Topic[];
  start: JobDraft;
  submit: string;
  onSubmit: (draft: JobDraft) => Promise<void>;
  onCancel?: () => void;
};

/** Şirket, rol ve konular. Elle eklemede ve düzenlemede aynı form kullanılır. */
export function JobForm({ topics, start, submit, onSubmit, onCancel }: Props) {
  const t = useTexts();
  const [draft, setDraft] = useState(start);
  const [saving, setSaving] = useState(false);
  const change = (part: Partial<JobDraft>) => setDraft((now) => ({ ...now, ...part }));
  const toggle = (id: string) =>
    change({
      topics: draft.topics.includes(id) ? draft.topics.filter((other) => other !== id) : [...draft.topics, id],
    });
  const send = async () => {
    setSaving(true);
    await onSubmit({ ...draft, company: draft.company.trim(), role: draft.role.trim() });
    setSaving(false);
  };
  return (
    <form
      className="job-form"
      onSubmit={(event) => {
        event.preventDefault();
        void send();
      }}
    >
      <div className="draft-fields">
        <label>
          {t.jobs.company}
          <input type="text" value={draft.company} onChange={(event) => change({ company: event.target.value })} />
        </label>
        <label>
          {t.jobs.role}
          <input type="text" required value={draft.role} onChange={(event) => change({ role: event.target.value })} />
        </label>
      </div>
      <fieldset className="picker">
        <legend>{t.jobs.pickTopics}</legend>
        {byArea(topics).map(({ area, topics }) => (
          <div key={area}>
            <p className="picker-area">
              <AreaMark area={area} />
              {t.areas[area]}
            </p>
            {topics.map((topic) => (
              <label key={topic.id} className="check">
                <input type="checkbox" checked={draft.topics.includes(topic.id)} onChange={() => toggle(topic.id)} />
                <span>{topic.name}</span>
              </label>
            ))}
          </div>
        ))}
      </fieldset>
      <div className="row">
        <button className="primary" disabled={saving || draft.role.trim() === ""}>
          {submit}
        </button>
        {onCancel && (
          <button type="button" className="secondary" onClick={onCancel}>
            {t.common.cancel}
          </button>
        )}
      </div>
    </form>
  );
}
