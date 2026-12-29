/**
 * Hata kutusu: ne oldu, verin ne durumda, şimdi ne yapmalı.
 *
 * Hatanın türünü Rust seçer (crates/mentor/src/trouble.rs); burada yalnızca o türün metni ve
 * düğmesi vardır. Öteki mentora kendiliğinden geçilmez: metin başka bir şirkete gideceği için
 * buna kullanıcı karar verir.
 */
import { useState } from "react";
import { api, type ErrorCode, type Failure, type Provider } from "./api";
import { useTexts } from "./i18n";
import { useLoad } from "./load";
import { useMentor } from "./mentor/MentorContext";
import { blocking, renewal } from "./mentor/resets";

/** Mentorun çalışırken verdiği hatalar. Bunlarda öteki mentorla denemek işe yarayabilir. */
const MENTOR_ERRORS: readonly ErrorCode[] = [
  "limit",
  "signed_out",
  "model",
  "offline",
  "timeout",
  "bad_output",
  "budget",
  "failed",
];
/** Aynı mentorla hemen yeniden denemek sonucu değiştirmez; ana düğme öteki mentor olur. */
const OTHER_FIRST: readonly ErrorCode[] = ["limit", "model"];

export function ErrorNote({ failure, onRetry }: { failure: Failure; onRetry?: () => void }) {
  const t = useTexts();
  const mentor = useMentor();
  const { code, message } = failure;
  const mine = mentor.connected;
  const fromMentor = mine !== null && MENTOR_ERRORS.includes(code);
  // `onRetry` yoksa sürecek yarım iş de yoktur. Hak dolduysa mentor değiştirmek yine işe yarar.
  const other: Provider | null = fromMentor && (onRetry || code === "limit") ? (mine === "claude" ? "chatgpt" : "claude") : null;

  const retry = onRetry && { text: t.common.retry, act: onRetry };
  const switchTo = other && {
    text: t.trouble.tryWith(t.mentor.names[other]),
    act: () => mentor.switchTo(other, onRetry),
  };
  const connect = { text: t.mentor.connectAny, act: () => mentor.open(onRetry) };
  const reconnect = mine && { text: t.trouble.reconnect, act: () => mentor.reconnect(mine, onRetry) };

  const choices =
    code === "no_mentor" || code === "not_installed"
      ? [connect]
      : code === "signed_out"
        ? [reconnect ?? connect, switchTo]
        : other && OTHER_FIRST.includes(code)
          ? [switchTo, retry]
          : [retry, switchTo];
  const [main, second] = choices.filter((choice) => !!choice);

  return (
    <div className="error" role="alert">
      <div className="stack">
        <p>{t.errors[code] ?? t.errors.core}</p>
        {code === "limit" && mine && <Renews provider={mine} />}
        {fromMentor && <p>{t.trouble.kept}</p>}
        {other && <p className="muted">{t.trouble.sends(t.mentor.names[other])}</p>}
        {(main || second) && (
          <div className="row">
            {main && (
              <button className="secondary small" onClick={main.act}>
                {main.text}
              </button>
            )}
            {second && (
              <button className="quiet" onClick={second.act}>
                {second.text}
              </button>
            )}
          </div>
        )}
        {/* Belge hatalarının metni zaten tam açıklamadır. */}
        {message && !code.startsWith("doc_") && <Details text={message} />}
      </div>
    </div>
  );
}

/** Dolan hak ne zaman açılır? Sormak kullanım hakkından düşmez; yanıt gelmezse bir şey yazılmaz. */
function Renews({ provider }: { provider: Provider }) {
  const t = useTexts();
  const { data: account } = useLoad(() => api.mentorAccount(provider), provider);
  const limit = blocking(account?.limits ?? []);
  const when = limit && renewal(limit, new Date(), t);
  return when ? <p>{t.trouble.renews(when)}</p> : null;
}

/** Programın kendi sözü. Rust adres, e-posta ve anahtar olabilecek parçaları önceden çıkarır. */
function Details({ text }: { text: string }) {
  const t = useTexts();
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
    } catch {
      // Pano kapalıysa metin elle seçilip kopyalanabilir.
    }
  };
  return (
    <details>
      <summary>{t.trouble.details}</summary>
      <p className="muted breakable">{text}</p>
      <button className="quiet" onClick={() => void copy()}>
        {copied ? t.trouble.copied : t.trouble.copy}
      </button>
    </details>
  );
}
