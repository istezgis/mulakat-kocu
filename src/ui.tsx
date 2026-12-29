/** Birden çok ekranın kullandığı küçük parçalar. */
import { openUrl } from "@tauri-apps/plugin-opener";
import { useId, useState } from "react";
import { type State, type Video, type Writing } from "./api";
import { ErrorNote } from "./ErrorNote";
import { useTexts } from "./i18n";

/** Ekrandaki üç grup, soldan sağa. Ölçülmemiş olan bir grupta durmaz, yazıyla söylenir. */
export const GROUPS = ["weak", "growing", "ready"] as const satisfies readonly State[];

/** Durum hapı: renk tek başına bir şey söylemez, adı hep yazar. */
export function StateTag({ state }: { state: State }) {
  const t = useTexts();
  return <span className={`state ${state}`}>{t.states[state]}</span>;
}

export function WritingNote({ writing, onRetry }: { writing: Writing | undefined; onRetry: () => void }) {
  const t = useTexts();
  if (!writing || writing.state === "stopped") return null;
  if (writing.state === "failed") return <ErrorNote failure={writing} onRetry={() => onRetry()} />;
  return (
    <p className="muted" role="status">
      {writing.state === "started" ? t.writing.started : t.writing.done(writing.count)}
    </p>
  );
}

/** Uzun bir iş başlamadan önce ne harcayacağı. */
export function Cost({ tokens }: { tokens: number }) {
  const t = useTexts();
  return <p className="muted">{t.common.cost(new Intl.NumberFormat(t.locale).format(tokens))}</p>;
}

/** Süren iş: ne olduğu yazar, istenirse iptal edilir. */
export function Busy({ children, onCancel }: { children: React.ReactNode; onCancel?: () => void }) {
  const t = useTexts();
  return (
    <div className="busy">
      <span className="busy-mark" aria-hidden="true" />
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
  /** Soru açılırken; metin o anki duruma göre değişecekse. */
  onAsk?: () => void;
  onConfirm: () => void;
};

/** İki adımlı işlem: önce ne olacağını yazar, sonra yapar. Odak güvenli seçenekte başlar. */
export function Confirm({ label, name, question, action, className = "quiet", onAsk, onConfirm }: ConfirmProps) {
  const t = useTexts();
  const [asking, setAsking] = useState(false);
  if (!asking) {
    return (
      <button
        className={className}
        aria-label={name}
        onClick={() => {
          onAsk?.();
          setAsking(true);
        }}
      >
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

/** Video satırları; başlığı ve listeyi çağıran koyar. */
export function VideoLinks({ videos }: { videos: Video[] }) {
  return videos.map((video) => (
    <li key={video.url}>
      <ExternalLink url={video.url}>{video.title}</ExternalLink>
      <span className="muted"> {video.channel}, YouTube</span>
    </li>
  ));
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
