import { useCallback, useEffect, useState } from "react";
import { api, type MentorChoice, type MentorStatus, type Settings, type Theme, type Writing } from "../api";
import { useTexts } from "../i18n";
import { WritingNote } from "../ui";

type Props = { settings: Settings; writing: Writing | undefined; onSave: (settings: Settings) => Promise<void> };

const SIGN_IN = { claude: "claude auth login", chatgpt: "codex login" };

export function SettingsScreen({ settings, writing, onSave }: Props) {
  const t = useTexts();
  const [profile, setProfile] = useState(settings.profile);
  const [saved, setSaved] = useState(false);

  return (
    <>
      <h1>{t.settings.title}</h1>
      <Choice
        label={t.settings.lang}
        value={settings.lang}
        options={{ tr: "Türkçe", en: "English" }}
        onChange={(lang) => void onSave({ ...settings, lang })}
      />
      <Choice<Theme>
        label={t.settings.theme}
        value={settings.theme}
        options={t.settings.themes}
        onChange={(theme) => void onSave({ ...settings, theme })}
      />

      <section>
        <Choice<MentorChoice>
          label={t.settings.mentor}
          value={settings.mentor}
          options={t.settings.mentors}
          onChange={(mentor) => void onSave({ ...settings, mentor })}
        />
        <p className="muted">{t.settings.mentorHint}</p>
        <Mentors />
        {settings.mentor !== "off" && (
          <div className="row">
            <button
              className="secondary"
              disabled={writing?.state === "started"}
              onClick={() => void api.writeQuestions()}
            >
              {t.settings.write}
            </button>
            <span className="muted">{t.settings.writeHint}</span>
          </div>
        )}
        <WritingNote writing={writing} />
      </section>

      <section>
        <label htmlFor="profile">{t.settings.profile}</label>
        <textarea
          id="profile"
          rows={6}
          value={profile}
          onChange={(event) => {
            setProfile(event.target.value);
            setSaved(false);
          }}
        />
        <p className="muted">{t.settings.profileHint}</p>
        <div className="row">
          <button
            className="secondary"
            onClick={() => void onSave({ ...settings, profile }).then(() => setSaved(true))}
          >
            {t.settings.save}
          </button>
          {saved && <span role="status">{t.settings.saved}</span>}
        </div>
      </section>

      <Mcp />
    </>
  );
}

function Mentors() {
  const t = useTexts();
  const [statuses, setStatuses] = useState<MentorStatus[]>();

  const check = useCallback(() => {
    setStatuses(undefined);
    void api.mentorStatus().then(setStatuses);
  }, []);
  useEffect(check, [check]);

  const describe = (status: MentorStatus) => {
    if (status.signed_in) return t.settings.signedIn(status.method);
    return status.installed ? t.settings.signedOut(SIGN_IN[status.provider]) : t.settings.missing;
  };

  if (!statuses) return <p role="status">{t.settings.checking}</p>;
  return (
    <>
      <dl className="statuses">
        {statuses.map((status) => (
          <div key={status.provider}>
            <dt>{t.settings.mentors[status.provider]}</dt>
            <dd className={status.signed_in ? "good" : "muted"}>{describe(status)}</dd>
          </div>
        ))}
      </dl>
      <button className="quiet" onClick={check}>
        {t.settings.recheck}
      </button>
    </>
  );
}

function Mcp() {
  const t = useTexts();
  const [program, setProgram] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  useEffect(() => void api.mcpProgram().then(setProgram), []);
  if (!program) return null;
  const command = `claude mcp add coach -- "${program}" mcp`;
  return (
    <section>
      <h2>{t.settings.mcp}</h2>
      <p className="muted">{t.settings.mcpHint}</p>
      <pre>{command}</pre>
      <button
        className="quiet"
        onClick={() => void navigator.clipboard.writeText(command).then(() => setCopied(true))}
      >
        {copied ? t.settings.copied : t.settings.copy}
      </button>
    </section>
  );
}

type ChoiceProps<T extends string> = {
  label: string;
  value: T;
  options: Record<T, string>;
  onChange: (value: T) => void;
};

/** Yan yana seçenekler. Altında gerçek radyo düğmeleri var; klavye ve ekran okuyucu tanır. */
function Choice<T extends string>({ label, value, options, onChange }: ChoiceProps<T>) {
  return (
    <fieldset className="choice">
      <legend>{label}</legend>
      <div>
        {(Object.keys(options) as T[]).map((key) => (
          <label key={key}>
            <input type="radio" name={label} checked={value === key} onChange={() => onChange(key)} />
            <span>{options[key]}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
