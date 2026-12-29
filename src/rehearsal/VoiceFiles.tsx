/** Konuşma tanıma dosyası: neden gerekli, ne kadar yer tutar; indir, sürdür, sil. */
import { useEffect, useState } from "react";
import { api, type Failure, toFailure, type VoiceFile } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import type { Loaded } from "../load";
import { Busy, Confirm } from "../ui";

export function VoiceFiles({ files }: { files: Loaded<VoiceFile[]> }) {
  const t = useTexts();
  const [loading, setLoading] = useState<{ size: VoiceFile["size"]; have: number }>();
  const [stuck, setStuck] = useState<{ failure: Failure; retry: () => void }>();
  useEffect(() => {
    const stop = api.onVoiceProgress((step) => setLoading((now) => (now?.size === step.size ? step : now)));
    return () => void stop.then((unlisten) => unlisten());
  }, []);

  const run = async (work: () => Promise<unknown>) => {
    setStuck(undefined);
    try {
      await work();
    } catch (error) {
      const failure = toFailure(error);
      // Kendi durdurduğu indirme hata değildir; inen bölüm durur.
      if (failure.code !== "cancelled") setStuck({ failure, retry: () => void run(work) });
    }
    setLoading(undefined);
    await files.reload();
  };
  const download = (file: VoiceFile) => {
    setLoading({ size: file.size, have: file.have });
    void run(() => api.downloadVoice(file.size));
  };

  if (files.failure) return <ErrorNote failure={files.failure} onRetry={() => void files.reload()} />;
  return (
    <div className="voice-files">
      <ul className="lines">
        {files.data?.map((file) => {
          const name = t.voice.sizes[file.size];
          const busy = loading?.size === file.size;
          return (
            <li key={file.size}>
              <div>
                <p>
                  <strong>{name}</strong>, {t.voice.megabytes(megabytes(file.bytes))}
                </p>
                <p className="muted">
                  {file.ready ? t.voice.ready : file.have > 0 && !busy ? t.voice.partly(megabytes(file.have)) : t.voice.about[file.size]}
                </p>
              </div>
              {busy ? (
                <Busy onCancel={() => void api.cancel("voice")}>
                  {t.voice.downloading(t.common.percent(loading.have / file.bytes))}
                </Busy>
              ) : (
                <>
                  {!file.ready && (
                    <button className="secondary small" disabled={!!loading} aria-label={`${name}: ${file.have > 0 ? t.voice.resume : t.voice.download}`} onClick={() => download(file)}>
                      {file.have > 0 ? t.voice.resume : t.voice.download}
                    </button>
                  )}
                  {file.have > 0 && (
                    <Confirm
                      label={t.common.remove}
                      name={`${name}: ${t.common.remove}`}
                      question={t.voice.removeAsk}
                      onConfirm={() => void run(() => api.removeVoice(file.size))}
                    />
                  )}
                </>
              )}
            </li>
          );
        })}
      </ul>
      {stuck && <ErrorNote failure={stuck.failure} onRetry={stuck.retry} />}
    </div>
  );
}

const megabytes = (bytes: number) => Math.round(bytes / 1024 / 1024);
