/** Birden çok ekranın kullandığı küçük parçalar. */
import { openUrl } from "@tauri-apps/plugin-opener";
import { useId, useState } from "react";
import { api, type Topic, type Video, type Writing } from "./api";
import { type Area, areaOf } from "./areas";
import { ErrorNote } from "./ErrorNote";
import { useTexts } from "./i18n";

/** crates/core/src/mastery.rs içindeki WEAK_BELOW ile aynı eşik. */
export const WEAK_BELOW = 0.6;

export function WritingNote({ writing }: { writing: Writing | undefined }) {
  const t = useTexts();
  if (!writing) return null;
  if (writing.state === "failed") return <ErrorNote failure={writing} onRetry={() => void api.writeQuestions()} />;
  return (
    <p className="muted" role="status">
      {writing.state === "started" ? t.writing.started : t.writing.done(writing.count)}
    </p>
  );
}

/** Süren iş: ne olduğu yazar, istenirse iptal edilir. */
export function Busy({ children, onCancel }: { children: React.ReactNode; onCancel?: () => void }) {
  const t = useTexts();
  return (
    <div className="busy">
      <span className="busy-mark" aria-hidden="true">
        <i />
        <i />
        <i />
      </span>
      <p role="status">{children}</p>
      {onCancel && (
        <button className="quiet" onClick={onCancel}>
          {t.common.cancel}
        </button>
      )}
    </div>
  );
}

type ConfirmProps = {
  /** İlk düğme. */
  label: string;
  /** Ekran okuyucuya hangi satır olduğunu söyler. */
  name?: string;
  question: string;
  /** Onay düğmesi; boşsa `label`. */
  action?: string;
  className?: string;
  onConfirm: () => void;
};

/** İki adımlı işlem: önce ne olacağını yazar, sonra yapar. Odak güvenli seçenekte başlar. */
export function Confirm({ label, name, question, action, className = "quiet", onConfirm }: ConfirmProps) {
  const t = useTexts();
  const [asking, setAsking] = useState(false);
  if (!asking) {
    return (
      <button className={className} aria-label={name} onClick={() => setAsking(true)}>
        {label}
      </button>
    );
  }
  return (
    <div className="confirm" role="group" aria-label={question}>
      <p>{question}</p>
      <button
        className="secondary small danger"
        onClick={() => {
          setAsking(false);
          onConfirm();
        }}
      >
        {action ?? label}
      </button>
      <button className="secondary small" autoFocus onClick={() => setAsking(false)}>
        {t.common.keep}
      </button>
    </div>
  );
}

type ChoiceProps<T extends string> = {
  label: string;
  value: T;
  options: Record<T, string>;
  disabled?: boolean;
  onChange: (value: T) => void;
};

/** Yan yana seçenekler. Altında gerçek radyo düğmeleri var; klavye ve ekran okuyucu tanır. */
export function Choice<T extends string>({ label, value, options, disabled, onChange }: ChoiceProps<T>) {
  const name = useId();
  return (
    <fieldset className="choice" disabled={disabled}>
      <legend>{label}</legend>
      <div>
        {(Object.keys(options) as T[]).map((key) => (
          <label key={key}>
            <input type="radio" name={name} checked={value === key} onChange={() => onChange(key)} />
            <span>{options[key]}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}

/** Alanın renkli karesi. Tek başına anlam taşımaz, yanında hep ad vardır. */
export function AreaMark({ area }: { area: Area }) {
  return <span className={`mark area-${area}`} aria-hidden="true" />;
}

export function TopicName({ id, name }: { id: string | null | undefined; name: string }) {
  return (
    <span className="topic-name">
      <AreaMark area={areaOf(id)} />
      <span>{name}</span>
    </span>
  );
}

/** Bundan çok soruda tek tek çentik okunmaz; yerine oran çizgisi çizilir. */
const MAX_NOTCHES = 24;

/** Konunun soruları: her çentik bir soru, dolu olan görüldü. Sayısı yanında ya da etikette yazar. */
export function Notches({ topic }: { topic: Topic }) {
  const area = areaOf(topic.id);
  if (topic.total > MAX_NOTCHES) {
    return (
      <span className={`notches solid area-${area}`} aria-hidden="true">
        <i style={{ width: `${(topic.seen / topic.total) * 100}%` }} />
      </span>
    );
  }
  return (
    <span className={`notches area-${area}`} aria-hidden="true">
      {Array.from({ length: topic.total }, (_, index) => (
        <i key={index} className={index < topic.seen ? "seen" : undefined} />
      ))}
    </span>
  );
}

export function ScoreText({ score }: { score: number | null }) {
  const t = useTexts();
  if (score === null) return <span className="score none">{t.common.unmeasured}</span>;
  return <span className="score">{t.common.percent(score)}</span>;
}

/** Bağlantı uygulamanın içinde değil, kullanıcının tarayıcısında açılır. */
export function ExternalLink({ url, children }: { url: string; children: React.ReactNode }) {
  return (
    <a
      href={url}
      onClick={(event) => {
        event.preventDefault();
        void openUrl(url);
      }}
    >
      {children}
    </a>
  );
}

export function VideoList({ videos }: { videos: Video[] }) {
  const t = useTexts();
  if (videos.length === 0) return null;
  return (
    <div className="videos">
      <h3>{t.quiz.videos}</h3>
      <ul>
        {videos.map((video) => (
          <li key={video.url}>
            <ExternalLink url={video.url}>{video.title}</ExternalLink>
            <span className="muted"> {video.channel}, YouTube</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Dosya seçme düğmesi. Aynı dosya yeniden seçilebilsin diye alan her seferinde boşaltılır. */
export function FileButton(props: {
  label: string;
  accept: string;
  multiple?: boolean;
  disabled?: boolean;
  primary?: boolean;
  onPick: (files: File[]) => void;
}) {
  return (
    <label className={props.primary ? "file primary" : "file secondary small"} aria-disabled={props.disabled}>
      {props.label}
      <input
        type="file"
        accept={props.accept}
        multiple={props.multiple}
        disabled={props.disabled}
        onChange={(event) => {
          const files = [...(event.target.files ?? [])];
          event.target.value = "";
          if (files.length > 0) props.onPick(files);
        }}
      />
    </label>
  );
}
