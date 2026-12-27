import { useTexts } from "../i18n";
import { AccountPanel } from "./AccountPanel";
import { Connect } from "./Connect";
import { Dialog } from "./Dialog";
import { useMentor } from "./MentorContext";

/** Mentor gereken her yerden açılan pencere. Kapatmak süren bağlanmayı durdurmaz; üst satırda görünür. */
export function ConnectDialog() {
  const t = useTexts();
  const { isOpen, close } = useMentor();
  if (!isOpen) return null;
  return (
    <Dialog title={t.mentor.dialogTitle} onClose={close}>
      <p className="muted">{t.mentor.dialogHint}</p>
      <Connect />
    </Dialog>
  );
}

/** Üst satırdaki "ChatGPT bağlı" yazısından açılır. Çıkış yapılınca gösterecek hesap kalmaz, kapanır. */
export function AccountDialog() {
  const t = useTexts();
  const { connected, isAccountOpen, showAccount } = useMentor();
  if (!isAccountOpen || !connected) return null;
  return (
    <Dialog title={t.account.title} onClose={() => showAccount(false)}>
      <AccountPanel key={connected} provider={connected} />
    </Dialog>
  );
}
