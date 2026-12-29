import { useId, useState } from "react";
import { api, type Failure, type MentorChoice, type Refill, type Settings, type Theme, toFailure, type Writing } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useLoad } from "../load";
import { AccountPanel } from "../mentor/AccountPanel";
import { Connect } from "../mentor/Connect";
import { useMentor } from "../mentor/MentorContext";
import { VoiceFiles } from "../rehearsal/VoiceFiles";
import { VoicePick } from "../rehearsal/VoicePick";
import { Choice, WritingNote } from "../ui";

type Props = { settings: Settings; writing: Writing | undefined; onWrite: (topics?: string[]) => void; onSave: (settings: Settings) => Promise<void> };

export function SettingsScreen({ settings, writing, onWrite, onSave }: Props) {
  const t = useTexts();
  const id = useId();
  const mentor = useMentor();
  const [profile, setProfile] = useState(settings.profile);
  const [saved, setSaved] = useState(false);
  const [failure, setFailure] = useState<Failure>();

  const run = async (work: () => Promise<void>) => {
    setFailure(undefined);
    try {
      await work();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };
  const save = (part: Partial<Settings>) => void run(() => onSave({ ...settings, ...part }));

  // Yazma başlayınca ve bitince sayılar değişir.
  const refill = useLoad(api.refill, writing);
  const voice = useLoad(api.voiceFiles);
  const signedIn = (mentor.statuses ?? []).filter((status) => status.signed_in);

  return (
    <div className="settings column">
      <h1>{t.settings.title}</h1>
      {failure && <ErrorNote failure={failure} />}
      <div className="settings-pair">
        <Choice
          label={t.settings.lang}
          value={settings.lang}
          options={{ tr: "Türkçe", en: "English" }}
          onChange={(lang) => save({ lang })}
        />
        <Choice<Theme>
          label={t.settings.theme}
          value={settings.theme}
          options={t.settings.themes}
          onChange={(theme) => save({ theme })}
        />
      </div>

      <section>
        <div className="spread">
          <h2>{t.settings.connection}</h2>
          <button className="quiet" onClick={() => void mentor.recheck()}>
            {t.mentor.recheck}
          </button>
        </div>
        <Connect />
        <Choice<MentorChoice>
          label={t.settings.mentor}
          value={settings.mentor}
          options={t.settings.mentors}
          onChange={(choice) => save({ mentor: choice })}
        />
        <p className="muted">{t.settings.mentorHint}</p>
        {settings.mentor !== "off" && (
          <>
            <Choice
              label={t.settings.refill}
              value={settings.refill ? "on" : "off"}
              options={t.settings.refillChoices}
              onChange={(choice) => save({ refill: choice === "on" })}
            />
            <p className="muted">{t.settings.refillHint}</p>
            {refill.data && <RefillState refill={refill.data} on={settings.refill} />}
          </>
        )}
        {settings.mentor !== "off" && (
          <div className="row">
            <button
              className="secondary"
              disabled={writing?.state === "started"}
              onClick={() => mentor.withMentor(() => onWrite([]))}
            >
              {t.settings.write}
            </button>
            <span className="muted">{t.settings.writeHint}</span>
          </div>
        )}
        <WritingNote writing={writing} onRetry={onWrite} />
      </section>

      {signedIn.length > 0 && (
        <section>
          <h2>{t.account.title}</h2>
          {signedIn.map(({ provider }) => (
            <AccountPanel key={provider} provider={provider} />
          ))}
        </section>
      )}

      <section>
        <h2>{t.voice.title}</h2>
        <p className="muted">{t.voice.settingsHint}</p>
        <VoiceFiles files={voice} />
      </section>

      <VoicePick settings={settings} onSave={save} />

      <section>
        <h2>
          <label htmlFor={id}>{t.settings.profile}</label>
        </h2>
        <textarea
          id={id}
          rows={5}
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
            onClick={() =>
              void run(async () => {
                await onSave({ ...settings, profile });
                setSaved(true);
              })
            }
          >
            {t.common.save}
          </button>
          {saved && <span role="status">{t.common.saved}</span>}
        </div>
      </section>
    </div>
  );
}

/** Bugün ne yazıldı ve arka plan yazımı bekliyorsa neden. */
function RefillState({ refill, on }: { refill: Refill; on: boolean }) {
  const t = useTexts();
  return (
    <div>
      <p>{t.settings.refillToday(refill.added, refill.batches, refill.max)}</p>
      {on && refill.hold && <p>{t.settings.refillHold[refill.hold]}</p>}
      {refill.error && <p>{t.settings.refillError(t.errors[refill.error] ?? t.errors.core)}</p>}
    </div>
  );
}
