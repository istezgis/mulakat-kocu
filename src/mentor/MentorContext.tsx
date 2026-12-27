/**
 * Mentorun durumu ve bağlanma akışı.
 *
 * Akış tek yerde tutulur: ilk ekran, Ayarlar, kenar çubuğu ve pencere aynı akışı gösterir,
 * bu yüzden iki yerden aynı anda `connect` çağrılamaz.
 */
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import {
  api,
  type ConnectHow,
  type ConnectStep,
  type Failure,
  type InstallInfo,
  type MentorChoice,
  type MentorStatus,
  type Provider,
  toFailure,
} from "../api";

export type Flow =
  | { at: "idle" }
  /** Program kurulu değil: ne, kimden, nereden kurulacağı gösterilir ve tek onay istenir. */
  | { at: "confirm"; provider: Provider; info: InstallInfo | undefined; failure?: Failure }
  | { at: "running"; provider: Provider; install: boolean; step: ConnectStep | undefined }
  | { at: "failed"; provider: Provider; failure: Failure };

type Mentor = {
  statuses: MentorStatus[] | undefined;
  checkFailure: Failure | undefined;
  recheck: () => Promise<void>;
  /** Seçime göre çalışacak mentor; yoksa null. */
  connected: Provider | null;
  choice: MentorChoice;
  flow: Flow;
  begin: (provider: Provider) => void;
  /** Girişi zaten açık olanı seçer; mentor "Kapalı" iken gerekir. */
  use: (provider: Provider) => void;
  install: () => void;
  cancel: () => void;
  dismiss: () => void;
  isOpen: boolean;
  /** Bağlanma penceresini açar. `then`: bağlanınca sürecek yarım iş. */
  open: (then?: () => void) => void;
  close: () => void;
  /** Kullanıcı öteki mentorla denemek istedi: onu seçer, gerekirse bağlar, sonra `then` sürer. */
  switchTo: (provider: Provider, then?: () => void) => void;
  /** Oturumu düşen mentora yeniden giriş yaptırır, sonra `then` sürer. */
  reconnect: (provider: Provider, then?: () => void) => void;
  /** Çıkış yapıldı; programın bildirdiği yeni durum yerine konur. */
  signedOut: (status: MentorStatus) => void;
  isAccountOpen: boolean;
  showAccount: (open: boolean) => void;
  /** Mentor varsa hemen yapar, yoksa önce bağlanmayı ister. */
  withMentor: (work: () => void) => void;
};

const nothing = () => {};
const MentorContext = createContext<Mentor>({
  statuses: undefined,
  checkFailure: undefined,
  recheck: async () => {},
  connected: null,
  choice: "auto",
  flow: { at: "idle" },
  begin: nothing,
  use: nothing,
  install: nothing,
  cancel: nothing,
  dismiss: nothing,
  isOpen: false,
  open: nothing,
  close: nothing,
  switchTo: nothing,
  reconnect: nothing,
  signedOut: nothing,
  isAccountOpen: false,
  showAccount: nothing,
  withMentor: nothing,
});
export const useMentor = () => useContext(MentorContext);

type Props = {
  choice: MentorChoice;
  /**
   * Bağlanınca ayarlar güncellenir; yarım iş ancak ondan sonra sürer.
   * `chosen`: kullanıcı bu mentoru adıyla seçti, "hangisi bağlıysa" ayarının önüne geçer.
   */
  onConnected: (provider: Provider, chosen: boolean) => Promise<void>;
  children: React.ReactNode;
};

export function MentorProvider({ choice, onConnected, children }: Props) {
  const [statuses, setStatuses] = useState<MentorStatus[]>();
  const [checkFailure, setCheckFailure] = useState<Failure>();
  const [flow, setFlow] = useState<Flow>({ at: "idle" });
  const [isOpen, setOpen] = useState(false);
  const [isAccountOpen, showAccount] = useState(false);
  const running = useRef<object | null>(null);
  const pending = useRef<(() => void) | undefined>(undefined);
  const chosen = useRef(false);
  /** Oturumu düşen mentor; yeniden denenince de giriş açılsın, eski duruma güvenilmesin. */
  const expired = useRef<Provider | null>(null);
  const connectedHandler = useRef(onConnected);
  connectedHandler.current = onConnected;

  const recheck = useCallback(async () => {
    setStatuses(undefined);
    setCheckFailure(undefined);
    try {
      setStatuses(await api.mentorStatus());
    } catch (error) {
      setCheckFailure(toFailure(error));
      setStatuses([]);
    }
  }, []);

  useEffect(() => {
    void recheck();
    const stop = api.onConnectStep((step) =>
      setFlow((now) => (now.at === "running" ? { ...now, step } : now)),
    );
    return () => void stop.then((unlisten) => unlisten());
  }, [recheck]);

  const replace = useCallback(
    (status: MentorStatus) =>
      setStatuses((now) => [...(now ?? []).filter((other) => other.provider !== status.provider), status]),
    [],
  );

  const connected = useMemo(() => {
    if (choice === "off") return null;
    const ready = (statuses ?? []).filter((status) => status.signed_in);
    const mine = choice === "auto" ? ready[0] : ready.find((status) => status.provider === choice);
    return mine?.provider ?? null;
  }, [choice, statuses]);

  const askInstall = useCallback(async (provider: Provider) => {
    setFlow({ at: "confirm", provider, info: undefined });
    // Bilgi gelene kadar kullanıcı vazgeçtiyse ekrana geri getirme.
    const show = (next: Flow) => setFlow((now) => (now.at === "confirm" && now.provider === provider ? next : now));
    try {
      show({ at: "confirm", provider, info: await api.installInfo(provider) });
    } catch (error) {
      show({ at: "confirm", provider, info: undefined, failure: toFailure(error) });
    }
  }, []);

  const finish = useCallback(async (provider: Provider) => {
    await connectedHandler.current(provider, chosen.current);
    chosen.current = false;
    expired.current = null;
    setFlow({ at: "idle" });
    setOpen(false);
    const work = pending.current;
    pending.current = undefined;
    work?.();
  }, []);

  const run = useCallback(
    async (provider: Provider, how: ConnectHow) => {
      // State yerine ref: aynı anda gelen iki tıklamanın ikisi de eski state'i görürdü.
      if (running.current) return;
      // Her denemenin kendi nesnesi var: iptal edilen denemenin geç gelen sonucu yenisini bozmaz.
      const mine = {};
      running.current = mine;
      setFlow({ at: "running", provider, install: how === "install", step: undefined });
      try {
        const status = await api.connect(provider, how);
        if (!status.signed_in) throw { code: "connect_failed", message: "" } satisfies Failure;
        replace(status);
        if (running.current === mine) await finish(provider);
      } catch (error) {
        if (running.current !== mine) return;
        const failure = toFailure(error);
        // Durum eskimiş olabilir: program bu arada kaldırıldıysa kurulum onayına geç.
        if (failure.code === "not_installed" && how !== "install") void askInstall(provider);
        else setFlow({ at: "failed", provider, failure });
      } finally {
        if (running.current === mine) running.current = null;
      }
    },
    [askInstall, finish, replace],
  );

  const begin = useCallback(
    (provider: Provider) => {
      if (running.current) return;
      const installed = statuses?.find((status) => status.provider === provider)?.installed ?? false;
      if (installed) void run(provider, expired.current === provider ? "again" : "installed");
      else void askInstall(provider);
    },
    [statuses, run, askInstall],
  );

  /** Girişi açık mentoru seçer. Ayar kaydedilemezse nedeni bağlanma penceresinde görünür. */
  const use = useCallback(
    (provider: Provider) => {
      chosen.current = true;
      finish(provider).catch((error) => {
        setFlow({ at: "failed", provider, failure: toFailure(error) });
        setOpen(true);
      });
    },
    [finish],
  );

  const open = useCallback((then?: () => void) => {
    // Sürmekte olan bağlanmanın yarım işi, "Göster" düğmesiyle silinmesin.
    if (then || !running.current) pending.current = then;
    setOpen(true);
  }, []);

  const value: Mentor = {
    statuses,
    checkFailure,
    recheck,
    connected,
    choice,
    flow,
    begin,
    use,
    install: () => flow.at === "confirm" && void run(flow.provider, "install"),
    // Rust eskisinin kapanmasını kendisi bekler; kullanıcı öteki sağlayıcıya hemen basabilir.
    cancel: () => {
      if (flow.at !== "running") return;
      running.current = null;
      setFlow({ at: "failed", provider: flow.provider, failure: { code: "cancelled", message: "" } });
      void api.cancel("connect");
    },
    dismiss: () => setFlow({ at: "idle" }),
    isOpen,
    open,
    switchTo: (provider, then) => {
      if (running.current) return setOpen(true);
      pending.current = then;
      if (statuses?.some((status) => status.provider === provider && status.signed_in)) return use(provider);
      chosen.current = true;
      setOpen(true);
      begin(provider);
    },
    reconnect: (provider, then) => {
      if (running.current) return setOpen(true);
      pending.current = then;
      expired.current = provider;
      setOpen(true);
      void run(provider, "again");
    },
    signedOut: (status) => {
      showAccount(false);
      replace(status);
    },
    isAccountOpen,
    showAccount,
    close: () => {
      setOpen(false);
      if (!running.current) {
        chosen.current = false;
        expired.current = null;
        pending.current = undefined;
        setFlow({ at: "idle" });
      }
    },
    withMentor: (work) => (connected ? work() : open(work)),
  };
  return <MentorContext.Provider value={value}>{children}</MentorContext.Provider>;
}
