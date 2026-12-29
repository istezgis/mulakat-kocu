/** Soruyu kim okusun? Kapatma, hız, doğal sesi indirme, dil başına ses seçimi ve dinleme. */
import { useEffect, useId, useRef, useState } from "react";
import { api, type Failure, type Lang, type Pace, type Settings, toFailure, type Voice } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useLoad } from "../load";
import { Choice } from "../ui";
import { NaturalFiles } from "./NaturalFiles";
import { voiceOf } from "./reading";

type Props = { settings: Settings; onSave: (part: Partial<Settings>) => void };

export function VoicePick({ settings, onSave }: Props) {
  const t = useTexts();
  const natural = useLoad(api.naturalVoice);
  const offered = natural.data?.supported === true;
  /** İndirilince ve silinince ses listesi değişir. */
  const ready = natural.data?.ready === true;
  return (
    <section>
      <h2>{t.voice.reader}</h2>
      <Choice
        label={t.voice.readAloud}
        value={settings.read_aloud ? "on" : "off"}
        options={t.voice.readAloudChoices}
        onChange={(choice) => onSave({ read_aloud: choice === "on" })}
      />
      <Choice<Pace>
        label={t.voice.pace}
        value={settings.voice_pace}
        options={t.voice.paces}
        onChange={(voice_pace) => onSave({ voice_pace })}
      />
      {offered && <NaturalFiles voice={natural} onSave={onSave} />}
      <LangVoice lang="tr" ready={ready} offered={offered} settings={settings} onPick={(voice_tr) => onSave({ voice_tr })} />
      <LangVoice lang="en" ready={ready} offered={offered} settings={settings} onPick={(voice_en) => onSave({ voice_en })} />
    </section>
  );
}

type LangProps = {
  lang: Lang;
  ready: boolean;
  /** Doğal ses yukarıda sunuluyor mu? Sunuluyorsa sistem ayarlarına yönlendirmeye gerek yok. */
  offered: boolean;
  settings: Settings;
  onPick: (voice: string) => void;
};

function LangVoice({ lang, ready, offered, settings, onPick }: LangProps) {
  const t = useTexts();
  const id = useId();
  const voices = useLoad(() => api.voices(lang), ready);
  const [failure, setFailure] = useState<Failure>();
  /** Doğal ses okuyamadı, sistemin sesi okudu. */
  const [fell, setFell] = useState(false);
  const [reading, setReading] = useState(false);
  /** Her dinlemede başka bir cümle. */
  const sample = useRef(0);
  const turn = useRef(0);
  useEffect(() => () => void api.hush().catch(() => {}), []);

  // Mac dışında, doğal ses inmediyse liste boş gelir; orada ses seçimi işletim sisteminindir.
  if (!voices.data?.length) return null;
  const chosen = voices.data.find((voice) => voice.id === voiceOf(settings, lang)) ?? voices.data[0]!;
  const hush = () => {
    turn.current++;
    setReading(false);
    void api.hush().catch(() => {});
  };
  const listen = async () => {
    const mine = ++turn.current;
    setFailure(undefined);
    setFell(false);
    setReading(true);
    try {
      const texts = t.voice.samples[lang];
      const problem = await api.speak(texts[sample.current++ % texts.length]!, lang, chosen.id, settings.voice_pace);
      if (turn.current === mine && problem) setFell(true);
    } catch (error) {
      if (turn.current === mine) setFailure(toFailure(error));
    }
    if (turn.current === mine) setReading(false);
  };
  const about = (voice: Voice) =>
    [voice.name, voice.female === null ? "" : voice.female ? t.voice.female : t.voice.male, voice.natural ? t.voice.natural : ""]
      .filter(Boolean)
      .join(", ");
  const name = t.voice.readerOf(t.rehearsal.langs[lang]);
  return (
    <div className="voice-pick">
      <label htmlFor={id}>{name}</label>
      <div className="row">
        <select
          id={id}
          value={chosen.id}
          onChange={(event) => {
            hush();
            onPick(event.target.value);
          }}
        >
          {voices.data.map((voice) => (
            <option key={voice.id} value={voice.id}>
              {about(voice)}
            </option>
          ))}
        </select>
        <button className="secondary small" aria-label={`${name}: ${reading ? t.voice.hush : t.voice.listen}`} onClick={() => (reading ? hush() : void listen())}>
          {reading ? t.voice.hush : t.voice.listen}
        </button>
      </div>
      {failure && <ErrorNote failure={failure} />}
      {fell && <p role="status">{t.voice.fell}</p>}
      {!offered && !voices.data.some((voice) => voice.natural) && <p className="muted">{t.voice.basicOnly}</p>}
    </div>
  );
}
