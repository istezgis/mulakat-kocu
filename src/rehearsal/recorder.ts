/**
 * Mikrofon ve kamera kaydı.
 *
 * Mikrofon yalnızca kayıt sürerken açıktır. Ses ve görüntü bellekte durur; buradan ağa ya da
 * diske giden bir yol yoktur.
 */
import type { Failure } from "../api";

/** Tek cevap en çok bu kadar sürer; dolunca kayıt kendiliğinden biter. */
export const MAX_SECONDS = 5 * 60;
/** Konuşma tanımanın beklediği örnekleme hızı. */
const RATE = 16_000;
/** Mülakat pozunda bu akış yeter; yarım saatlik video bellekte 250 MB'ı geçmez. */
const VIDEO_BITS = 1_000_000;
const VIDEO_TYPES = ["video/mp4", "video/webm;codecs=vp8,opus", "video/webm"];

export type Take = { sound: Uint8Array; seconds: number; video: Blob | null };
export type Recorder = { finish: () => Promise<Take>; drop: () => void };

export const closeStream = (stream: MediaStream) => stream.getTracks().forEach((track) => track.stop());

export const openCamera = () =>
  navigator.mediaDevices.getUserMedia({ video: { width: { ideal: 1280 }, height: { ideal: 720 } } });

/** `camera` verilirse aynı anda görüntü de kaydedilir. */
export async function startRecording(camera: MediaStream | null): Promise<Recorder> {
  const microphone = await navigator.mediaDevices.getUserMedia({ audio: true });
  const context = new AudioContext({ sampleRate: RATE });
  const release = () => {
    closeStream(microphone);
    if (context.state !== "closed") void context.close();
  };
  try {
    await context.audioWorklet.addModule("/listen.js");
    const pieces: Float32Array[] = [];
    const listener = new AudioWorkletNode(context, "listen", { numberOfOutputs: 0 });
    listener.port.onmessage = (event: MessageEvent<Float32Array>) => pieces.push(event.data);
    const film = camera && filmOf(new MediaStream([...camera.getVideoTracks(), ...microphone.getAudioTracks()]));
    context.createMediaStreamSource(microphone).connect(listener);
    await context.resume();
    return {
      finish: async () => {
        const video = film ? await film.finish() : null;
        await context.suspend();
        // Yolda olan son parçalar da gelsin.
        await new Promise((done) => setTimeout(done));
        release();
        const sound = toBytes(pieces);
        return { sound, seconds: Math.round(sound.length / 2 / RATE), video };
      },
      drop: () => {
        film?.drop();
        release();
      },
    };
  } catch (error) {
    release();
    throw error;
  }
}

function filmOf(stream: MediaStream) {
  const type = VIDEO_TYPES.find((one) => MediaRecorder.isTypeSupported(one));
  const recorder = new MediaRecorder(stream, { ...(type && { mimeType: type }), videoBitsPerSecond: VIDEO_BITS });
  const pieces: Blob[] = [];
  recorder.ondataavailable = (event) => void (event.data.size > 0 && pieces.push(event.data));
  recorder.start(1000);
  return {
    finish: () =>
      new Promise<Blob>((done) => {
        const result = () => done(new Blob(pieces, { type: recorder.mimeType }));
        // Kamera kayıt sürerken çıkarıldıysa kayıt zaten durmuştur.
        if (recorder.state === "inactive") return result();
        recorder.onstop = result;
        recorder.stop();
      }),
    drop: () => {
      if (recorder.state !== "inactive") recorder.stop();
      pieces.length = 0;
    },
  };
}

/** −1..1 arası örnekleri 16 bit tam sayıya çevirir (küçük bayt önce). */
export function toBytes(pieces: Float32Array[]): Uint8Array {
  const bytes = new Uint8Array(pieces.reduce((sum, piece) => sum + piece.length, 0) * 2);
  const view = new DataView(bytes.buffer);
  let at = 0;
  for (const piece of pieces) {
    for (const sample of piece) {
      view.setInt16(at, Math.max(-1, Math.min(1, sample)) * 32_767, true);
      at += 2;
    }
  }
  return bytes;
}

/** Tarayıcının izin ve aygıt hatası → kullanıcıya ne yapacağını söyleyen kod. */
export function mediaFailure(error: unknown, camera: boolean): Failure {
  const name = error instanceof DOMException ? error.name : "";
  const kind = camera ? "camera" : "microphone";
  if (name === "NotAllowedError" || name === "SecurityError") return { code: `${kind}_denied`, message: "" };
  if (name === "NotFoundError" || name === "OverconstrainedError") return { code: `${kind}_missing`, message: "" };
  return { code: `${kind}_busy`, message: String(error) };
}
