/** Soruyu kim okusun? Kapatma, dil başına ses seçimi ve her sesi dinleme. */
import { useEffect, useRef, useState } from "react";
import { api, type Failure, type Lang, type Settings, toFailure, type Voice } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useLoad } from "../load";
import { Choice } from "../ui";
import { voiceOf } from "./reading";

type Props = { settings: Settings; onSave: (part: Partial<Settings>) => void };

export function VoicePick({ settings, onSave }: Props) {
  const t = useTexts();
  return (
    <section>
      <h2>{t.voice.reader}</h2>
      <Choice
        label={t.voice.readAloud}
        value={settings.read_aloud ? "on" : "off"}
        options={t.voice.readAloudChoices}
        onChange={(choice) => onSave({ read_aloud: choice === "on" })}
      />
      <LangVoices lang="tr" settings={settings} onPick={(voice_tr) => onSave({ voice_tr })} />
      <LangVoices lang="en" settings={settings} onPick={(voice_en) => onSave({ voice_en })} />
    </section>
  );
}

function LangVoices({ lang, settings, onPick }: { lang: Lang; settings: Settings; onPick: (voice: string) => void }) {
  const t = useTexts();
  const voices = useLoad(() => api.voices(lang));
  const [failure, setFailure] = useState<Failure>();
  const [reading, setReading] = useState<string>();
  /** Her dinlemede başka bir cümle. */
  const sample = useRef(0);
  const turn = useRef(0);
  useEffect(() => () => void api.hush().catch(() => {}), []);

  // Mac dışında liste boş gelir; orada ses seçimi işletim sisteminindir.
  if (!voices.data?.length) return null;
  const listen = async (voice: Voice) => {
    const mine = ++turn.current;
    setFailure(undefined);
    if (reading === voice.id) {
      setReading(undefined);
      await api.hush().catch(() => {});
      return;
    }
    setReading(voice.id);
    try {
      const texts = t.voice.samples[lang];
      await api.speak(texts[sample.current++ % texts.length]!, lang, voice.id);
    } catch (error) {
      setFailure(toFailure(error));
    }
    if (turn.current === mine) setReading(undefined);
  };
  const chosen = voices.data.find((voice) => voice.id === voiceOf(settings, lang)) ?? voices.data[0]!;
  const natural = voices.data.some((voice) => voice.natural);
  return (
    <fieldset className="voices">
      <legend>{t.voice.readerOf(t.rehearsal.langs[lang])}</legend>
      <ul className="lines">
        {voices.data.map((voice) => (
          <li key={voice.id} className="document">
            <label>
              <input type="radio" name={`voice-${lang}`} checked={voice === chosen} onChange={() => onPick(voice.id)} />{" "}
              {voice.name}{" "}
              <span className="muted">
                {[voice.lang, voice.female === null ? "" : voice.female ? t.voice.female : t.voice.male, voice.natural ? t.voice.natural : ""]
                  .filter(Boolean)
                  .join(", ")}
              </span>
            </label>
            <button
              className="secondary small"
              aria-label={`${voice.name}, ${voice.lang}: ${reading === voice.id ? t.voice.hush : t.voice.listen}`}
              onClick={() => void listen(voice)}
            >
              {reading === voice.id ? t.voice.hush : t.voice.listen}
            </button>
          </li>
        ))}
      </ul>
      {failure && <ErrorNote failure={failure} />}
      {!natural && <p className="muted">{t.voice.basicOnly}</p>}
    </fieldset>
  );
}
