/** Birden çok ekranın kullandığı küçük parçalar. */
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Failure, Video, Writing } from "./api";
import { useTexts } from "./i18n";

export function ErrorNote({ failure }: { failure: Failure }) {
  const t = useTexts();
  // Yalnızca programın kendi söylediği ayrıntı işe yarar ("kullanım hakkın doldu" gibi).
  const detail = failure.code === "failed" || failure.code === "core" ? failure.message : "";
  return (
    <p className="error" role="alert">
      {t.errors[failure.code]} {detail}
    </p>
  );
}

export function WritingNote({ writing }: { writing: Writing | undefined }) {
  const t = useTexts();
  if (!writing) return null;
  if (writing.state === "failed") return <ErrorNote failure={writing} />;
  return (
    <p className="mentor-line" role="status">
      {writing.state === "started" ? t.writing.started : t.writing.done(writing.count)}
    </p>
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
