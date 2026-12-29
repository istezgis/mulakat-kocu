/**
 * Konuşarak cevap: soru okunur, kullanıcı konuşur, konuşma bu bilgisayarda yazıya çevrilir.
 * Çevrilen yazı gönderilmez; önce `onHeard` ile düzeltilebilir metin olarak önüne gelir.
 */
import { useEffect, useRef, useState } from "react";
import { api, type Failure, type Heard, type Lang, type Settings, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { Busy } from "../ui";
import { useReading, voiceOf } from "./reading";
import { MAX_SECONDS, mediaFailure, type Recorder, startRecording, type Take } from "./recorder";

type Props = {
  question: string;
  lang: Lang;
  settings: Settings;
  /** Prova ekranı görünür mü? Görünmezken mikrofon açık kalmaz. */
  active: boolean;
  camera: MediaStream | null;
  onHeard: (heard: Heard) => void;
  onFilm: (film: Blob) => void;
  onType: () => void;
  /** Soruyu geçme düğmesi; öteki düğmelerle aynı satırda durur. */
  skip: React.ReactNode;
};

type Stage = { at: "ready" } | { at: "opening" } | { at: "recording" } | { at: "hearing" };

export function SpokenAnswer({ question, lang, settings, active, camera, onHeard, onFilm, onType, skip }: Props) {
  const t = useTexts();
  const [stage, setStage] = useState<Stage>({ at: "ready" });
  const [failure, setFailure] = useState<Failure>();
  const [seconds, setSeconds] = useState(0);
  const recorder = useRef<Recorder>(undefined);
  /** Çevrilemeyen kayıt; yeniden denerken bir daha konuşmak gerekmez. */
  const take = useRef<Take>(undefined);
  const gone = useRef(false);
  const reading = useReading(
    question,
    lang,
    voiceOf(settings, lang),
    settings.voice_pace,
    active && stage.at === "ready" && !failure,
    settings.read_aloud,
  );

  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
      recorder.current?.drop();
      recorder.current = undefined;
    };
  }, []);

  const start = async () => {
    reading.stop();
    setFailure(undefined);
    setSeconds(0);
    setStage({ at: "opening" });
    try {
      const mine = await startRecording(camera);
      // İzin sorulurken ekrandan çıkıldıysa mikrofon açık kalmasın.
      if (gone.current) return mine.drop();
      recorder.current = mine;
      setStage({ at: "recording" });
    } catch (error) {
      if (gone.current) return;
      setFailure(mediaFailure(error, false));
      setStage({ at: "ready" });
    }
  };
  const hear = async (from: Take) => {
    setFailure(undefined);
    setStage({ at: "hearing" });
    try {
      const text = await api.transcribe(from.sound, lang);
      if (!gone.current) onHeard({ text, seconds: from.seconds });
    } catch (error) {
      if (gone.current) return;
      const failure = toFailure(error);
      if (failure.code !== "cancelled") setFailure(failure);
      setStage({ at: "ready" });
    }
  };
  const finish = async () => {
    const mine = recorder.current;
    if (!mine) return;
    recorder.current = undefined;
    setStage({ at: "hearing" });
    const done = await mine.finish();
    take.current = done;
    if (gone.current) return;
    if (done.video) onFilm(done.video);
    await hear(done);
  };

  const recording = stage.at === "recording";
  useEffect(() => {
    if (!recording) return;
    const timer = setInterval(() => setSeconds((now) => now + 1), 1000);
    return () => clearInterval(timer);
  }, [recording]);
  useEffect(() => {
    if (recording && (!active || seconds >= MAX_SECONDS)) void finish();
  });

  if (stage.at === "hearing") return <Busy onCancel={() => void api.cancel("hearing")}>{t.voice.hearing}</Busy>;
  if (recording) {
    return (
      <div className="spoken">
        <p className="recording">
          <span className="recording-mark" aria-hidden="true" />
          <span role="status">{camera ? t.voice.filming : t.voice.recording}</span>
          <span className="muted">
            {clock(seconds)} / {clock(MAX_SECONDS)}
          </span>
        </p>
        <div className="row">
          <button className="primary" autoFocus onClick={() => void finish()}>
            {t.voice.finish}
          </button>
          {skip}
        </div>
      </div>
    );
  }
  return (
    <div className="spoken">
      {failure && (
        <ErrorNote
          failure={failure}
          // Sessiz kayıt yeniden çevrilince de sessizdir; o zaman yeniden konuşulur.
          onRetry={() => void (take.current && failure.code.startsWith("voice_") && failure.code !== "voice_silent" ? hear(take.current) : start())}
        />
      )}
      {reading.state === "silent" && <p className="muted">{t.voice.noVoice(t.rehearsal.langs[lang])}</p>}
      <div className="row">
        {!failure && (
          <button className="primary" disabled={stage.at === "opening"} onClick={() => void start()}>
            {t.voice.start}
          </button>
        )}
        {(reading.state === "reading" || reading.state === "idle") && !failure && (
          <button className="secondary" onClick={reading.state === "reading" ? reading.stop : reading.read}>
            {reading.state === "reading" ? t.voice.hush : settings.read_aloud ? t.voice.again : t.voice.read}
          </button>
        )}
        <button className="secondary" onClick={onType}>
          {t.voice.type}
        </button>
        {skip}
      </div>
      <p className="muted">{camera ? t.voice.filmPrivacy : t.voice.privacy}</p>
    </div>
  );
}

const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
