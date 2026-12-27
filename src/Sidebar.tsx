import { APP_NAME } from "./app-name";
import { useTexts } from "./i18n";
import { BrandMark, Icon } from "./icons";
import { MentorState } from "./mentor/MentorState";

const TABS = ["today", "topics", "jobs", "cases", "score", "settings"] as const;
export type Tab = (typeof TABS)[number];

export function Sidebar({ tab, onGo }: { tab: Tab; onGo: (tab: Tab) => void }) {
  const t = useTexts();
  return (
    <div className="sidebar">
      <p className="brand">
        <BrandMark />
        <span>{APP_NAME}</span>
      </p>
      <nav aria-label={APP_NAME}>
        {TABS.map((name) => (
          <button key={name} className="tab" aria-current={tab === name ? "page" : undefined} onClick={() => onGo(name)}>
            <Icon name={name} />
            <span>{t.nav[name]}</span>
          </button>
        ))}
      </nav>
      <MentorState />
    </div>
  );
}
