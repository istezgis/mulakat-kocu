/** Görüntülü provanın kayıtları: izle, sakla ya da sil. Saklanmayan kayıt yalnızca bellektedir. */
import { useEffect, useMemo, useState } from "react";
import { api, type Failure, type Lang, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { Confirm } from "../ui";

/** `reply`: provadaki kaçıncı cevap. Cevap yeniden söylenirse kaydı da yenilenir. */
export type Film = { run: number; reply: number; asked: string; blob: Blob; kept?: string };

type Props = { films: Film[]; lang: Lang; onChange: (films: Film[]) => void };

export function Films({ films, lang, onChange }: Props) {
  const t = useTexts();
  if (films.length === 0) return null;
  return (
    <section className="films">
      <h2>{t.voice.films}</h2>
      <p className="muted">{t.voice.filmsHint}</p>
      <ul className="lines">
        {films.map((film) => (
          <FilmLine
            key={film.reply}
            film={film}
            lang={lang}
            onKept={(kept) => onChange(films.map((one) => (one === film ? { ...film, kept } : one)))}
            onDrop={() => onChange(films.filter((one) => one !== film))}
          />
        ))}
      </ul>
      {films.length > 1 && (
        <Confirm label={t.voice.dropAll} question={t.voice.dropAllAsk} onConfirm={() => onChange([])} />
      )}
    </section>
  );
}

type LineProps = { film: Film; lang: Lang; onKept: (name: string) => void; onDrop: () => void };

function FilmLine({ film, lang, onKept, onDrop }: LineProps) {
  const t = useTexts();
  const [failure, setFailure] = useState<Failure>();
  const [saving, setSaving] = useState(false);
  const url = useMemo(() => URL.createObjectURL(film.blob), [film.blob]);
  useEffect(() => () => URL.revokeObjectURL(url), [url]);
  const run = async (work: () => Promise<void>) => {
    setFailure(undefined);
    setSaving(true);
    try {
      await work();
    } catch (error) {
      setFailure(toFailure(error));
    }
    setSaving(false);
  };
  const keep = () => void run(async () => onKept(await api.keepRecording(film.blob, film.reply + 1)));
  return (
    <li className="film">
      <p lang={lang}>{film.asked}</p>
      <video src={url} controls playsInline preload="metadata" />
      <div className="row">
        {film.kept ? (
          <>
            <p role="status">{t.voice.kept(film.kept)}</p>
            <button className="secondary small" onClick={() => void run(api.showRecordings)}>
              {t.voice.showKept}
            </button>
          </>
        ) : (
          <button className="secondary small" disabled={saving} onClick={keep}>
            {t.voice.keep}
          </button>
        )}
        <button className="quiet" onClick={onDrop}>
          {film.kept ? t.voice.hide : t.common.remove}
        </button>
      </div>
      {failure && <ErrorNote failure={failure} onRetry={film.kept ? undefined : keep} />}
    </li>
  );
}
