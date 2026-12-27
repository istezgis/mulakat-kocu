/**
 * Çizilirken hata veren ekranı yakalar; yoksa React bütün pencereyi boşaltırdı.
 * React bunu yalnızca sınıf bileşenlerinde destekler. Blazor'daki `<ErrorBoundary>` ile aynı iş.
 */
import { Component } from "react";
import { useTexts } from "./i18n";

export class Boundary extends Component<{ children: React.ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return <Reopen onReopen={() => this.setState({ failed: false })} />;
  }
}

function Reopen({ onReopen }: { onReopen: () => void }) {
  const t = useTexts();
  return (
    <div className="error" role="alert">
      <p>{t.trouble.screen}</p>
      <button className="secondary small" onClick={onReopen}>
        {t.trouble.reopen}
      </button>
    </div>
  );
}
