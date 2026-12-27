import { useState } from "react";
import type { Need, Requirement, Topic } from "../api";
import { useTexts } from "../i18n";
import { Choice } from "../ui";

type Props = {
  requirement: Requirement;
  topics: Topic[];
  onSave: (next: Requirement) => Promise<void>;
  onCancel: () => void;
};

export function RequirementForm({ requirement, topics, onSave, onCancel }: Props) {
  const t = useTexts();
  const [next, setNext] = useState(requirement);
  const change = (part: Partial<Requirement>) => setNext((now) => ({ ...now, ...part }));
  return (
    <form
      className="requirement-form"
      onSubmit={(event) => {
        event.preventDefault();
        void onSave({ ...next, text: next.text.trim() });
      }}
    >
      <label>
        {t.jobs.requirement}
        <input type="text" required value={next.text} onChange={(event) => change({ text: event.target.value })} />
      </label>
      <div className="row">
        <Choice<Need>
          label={t.jobs.needLabel}
          value={next.need}
          options={t.jobs.need}
          onChange={(need) => change({ need })}
        />
        <label className="years">
          {t.jobs.years}
          <input
            type="number"
            min={0}
            max={50}
            value={next.years ?? ""}
            onChange={(event) => change({ years: event.target.value === "" ? null : Number(event.target.value) })}
          />
        </label>
        <label>
          {t.jobs.topic}
          <select value={next.topic ?? ""} onChange={(event) => change({ topic: event.target.value || null })}>
            <option value="">{t.jobs.noTopic}</option>
            {topics.map((topic) => (
              <option key={topic.id} value={topic.id}>
                {topic.name}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="row">
        <button className="secondary small" disabled={next.text.trim() === ""}>
          {t.common.save}
        </button>
        <button type="button" className="quiet" onClick={onCancel}>
          {t.common.cancel}
        </button>
      </div>
    </form>
  );
}
