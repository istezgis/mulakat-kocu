import { APP_NAME } from "./app-name";
import { BrandMark } from "./BrandMark";
import { useTexts } from "./i18n";
import { MentorState } from "./mentor/MentorState";

const TABS = ["today", "courses", "topics", "jobs", "cases", "rehearsal", "score", "settings"] as const;
export type Tab = (typeof TABS)[number];

export function TopBar({ tab, onGo }: { tab: Tab; onGo: (tab: Tab) => void }) {
  const t = useTexts();
  return (
    <header className="topbar">
      <BrandMark />
      <nav aria-label={APP_NAME}>
        {TABS.map((name) => (
          <button key={name} className="tab" aria-current={tab === name ? "page" : undefined} onClick={() => onGo(name)}>
            {t.nav[name]}
          </button>
        ))}
      </nav>
      <MentorState />
    </header>
  );
}
