import { useLayoutEffect, useRef, useState } from "react";
import { useTexts } from "../i18n";

/**
 * Uzun şık metni iki satırda kısalır, düğmeyle açılır. Kısalık harf sayısından değil gerçek
 * yükseklikten anlaşılır; pencere daralınca yeniden ölçülür. Metnin tamamı hep sayfadadır.
 */
export function Clamp({ children }: { children: string }) {
  const t = useTexts();
  const text = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const [long, setLong] = useState(false);

  useLayoutEffect(() => {
    if (open) return;
    const measure = () => {
      const element = text.current;
      if (element) setLong(element.scrollHeight > element.clientHeight + 1);
    };
    measure();
    // Yazı tipi sonradan yüklenirse satır sayısı değişebilir.
    void document.fonts?.ready.then(measure);
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, [open, children]);

  return (
    <span className="clamp">
      <span ref={text} className={open ? "clamp-text" : "clamp-text short"}>
        {children}
      </span>
      {long && (
        <button className="quiet" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t.quiz.showLess : t.quiz.showAll}
        </button>
      )}
    </span>
  );
}
