/** Doğal ses: ne olduğu, boyutu, kaynağı ve lisansı; indir, sürdür, sil. İndirme yalnızca düğmeyle başlar. */
import { useEffect, useState } from "react";
import { api, type Failure, type NaturalVoice, type Settings, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import type { Loaded } from "../load";
import { Busy, Confirm, ExternalLink } from "../ui";

const SOURCE = "https://huggingface.co/supertone-oss-archive/supertonic-3";

type Props = { voice: Loaded<NaturalVoice>; onSave: (part: Partial<Settings>) => void };

export function NaturalFiles({ voice, onSave }: Props) {
  const t = useTexts();
  const [have, setHave] = useState<number>();
  const [stuck, setStuck] = useState<{ failure: Failure; retry: () => void }>();
  useEffect(() => {
    const stop = api.onNaturalProgress((bytes) => setHave((now) => (now === undefined ? now : bytes)));
    return () => void stop.then((unlisten) => unlisten());
  }, []);

  const run = async (work: () => Promise<unknown>) => {
    setStuck(undefined);
    try {
      await work();
    } catch (error) {
      const failure = toFailure(error);
      if (failure.code !== "cancelled") setStuck({ failure, retry: () => void run(work) });
    }
    setHave(undefined);
    await voice.reload();
  };
  const download = () =>
    run(async () => {
      setHave(voice.data?.have ?? 0);
      await api.downloadNatural();
      // İndiren bu sesi duymak istiyordur: eski seçim kalkar, listenin başındaki doğal ses okur.
      onSave({ voice_tr: "", voice_en: "" });
    });

  if (!voice.data) return voice.failure ? <ErrorNote failure={voice.failure} onRetry={() => void voice.reload()} /> : null;
  const { bytes, have: kept, ready, license } = voice.data;
  const partly = kept > 0 && !ready;
  return (
    <div className="natural">
      <p>{ready ? t.natural.ready : t.natural.offer}</p>
      <p className="muted">
        {partly && have === undefined ? t.voice.partly(megabytes(kept)) : t.voice.megabytes(megabytes(bytes))}, {t.natural.source}{" "}
        <ExternalLink url={SOURCE}>Supertonic 3, Hugging Face</ExternalLink>
      </p>
      <details className="fold">
        <summary>{t.natural.license}</summary>
        <div className="license">
          <p>{t.natural.rules}</p>
          <ul>
            {t.natural.forbidden.map((rule) => (
              <li key={rule}>{rule}</li>
            ))}
          </ul>
          <p className="muted">{t.natural.original}</p>
          <pre tabIndex={0} aria-label={t.natural.license}>
            {license}
          </pre>
        </div>
      </details>
      {!ready && <p className="muted">{t.natural.accept}</p>}
      {have !== undefined ? (
        <Busy onCancel={() => void api.cancel("natural")}>{t.voice.downloading(t.common.percent(have / bytes))}</Busy>
      ) : (
        <div className="row">
          {!ready && (
            <button className="secondary" onClick={() => void download()}>
              {partly ? t.voice.resume : t.natural.download}
            </button>
          )}
          {kept > 0 && (
            <Confirm label={t.common.remove} name={`${t.natural.name}: ${t.common.remove}`} question={t.natural.removeAsk} onConfirm={() => void run(api.removeNatural)} />
          )}
        </div>
      )}
      {stuck && <ErrorNote failure={stuck.failure} onRetry={stuck.retry} />}
    </div>
  );
}

const megabytes = (bytes: number) => Math.round(bytes / 1024 / 1024);
