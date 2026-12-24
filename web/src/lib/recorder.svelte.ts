//! Enregistre un message vocal.

import type { Prepared } from '../core/types.ts';

/** Le premier que ce navigateur sait écrire, du plus lu au moins lu ailleurs. */
const FORMATS = ['audio/mp4;codecs=mp4a.40.2', 'audio/mp4;codecs=opus', 'audio/webm;codecs=opus'];
const BITS_PER_SECOND = 32_000;
const LONGEST_SECONDS = 15 * 60;
const TICK_MILLISECONDS = 100;
/** Combien de barres montre un message vocal. */
export const BARS = 48;

export type MicrophoneProblem = 'refused' | 'missing' | 'busy';

export class Recorder {
  /** La durée enregistrée. */
  seconds = $state(0);
  /** Les derniers niveaux entendus, de 0 à 255. */
  bars = $state.raw<number[]>([]);
  /** Arrêté tout seul : il reste à l'envoyer ou à le jeter. */
  full = $state(false);
  started = $state(false);

  readonly #levels: number[] = [];
  #stream: MediaStream | undefined;
  #sound: AudioContext | undefined;
  #recording: MediaRecorder | undefined;
  #ended: Promise<Blob> | undefined;
  #tick: ReturnType<typeof setInterval> | undefined;
  #cancelled = false;

  /** Rejette avec un `MicrophoneProblem`. */
  async start(): Promise<void> {
    let stream: MediaStream;
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1 } });
    } catch (error) {
      throw problemOf(error);
    }
    this.#stream = stream;
    // Parti pendant que le navigateur demandait l'autorisation.
    if (this.#cancelled) return this.#release();

    const mimeType = FORMATS.find((format) => MediaRecorder.isTypeSupported(format));
    const options = { audioBitsPerSecond: BITS_PER_SECOND, ...(mimeType && { mimeType }) };
    const recording = (this.#recording = new MediaRecorder(stream, options));
    this.#ended = new Promise((resolve) => {
      const parts: Blob[] = [];
      recording.ondataavailable = ({ data }) => void parts.push(data);
      recording.onstop = () => {
        // Le micro a peut-être été débranché.
        this.full = true;
        this.#release();
        resolve(new Blob(parts, { type: recording.mimeType }));
      };
    });
    recording.start();
    this.#listen(stream);
    this.started = true;
  }

  #listen(stream: MediaStream): void {
    const sound = (this.#sound = new AudioContext());
    const analyser = sound.createAnalyser();
    sound.createMediaStreamSource(stream).connect(analyser);
    const wave = new Float32Array(analyser.fftSize);
    const start = performance.now();
    this.#tick = setInterval(() => {
      this.seconds = Math.min(LONGEST_SECONDS, (performance.now() - start) / 1_000);
      analyser.getFloatTimeDomainData(wave);
      this.#levels.push(levelOf(wave));
      this.bars = this.#levels.slice(-BARS);
      if (this.seconds >= LONGEST_SECONDS) this.#recording!.stop();
    }, TICK_MILLISECONDS);
  }

  /** Rejette avec un `MicrophoneProblem` si le micro n'a rien donné. */
  async stop(): Promise<Prepared> {
    if (this.#recording!.state !== 'inactive') this.#recording!.stop();
    const blob = await this.#ended!;
    if (blob.size === 0) throw 'busy' satisfies MicrophoneProblem;
    return {
      blob,
      name: blob.type.startsWith('audio/webm') ? 'vocal.webm' : 'vocal.m4a',
      details: {
        kind: 'voice',
        seconds: Math.max(1, Math.round(this.seconds)),
        bars: summarized(this.#levels),
      },
    };
  }

  cancel(): void {
    this.#cancelled = true;
    this.#release();
  }

  /** Rend le micro. */
  #release(): void {
    clearInterval(this.#tick);
    for (const track of this.#stream?.getTracks() ?? []) track.stop();
    void this.#sound?.close();
    this.#sound = undefined;
  }
}

function problemOf(error: unknown): MicrophoneProblem {
  const name = error instanceof DOMException ? error.name : '';
  if (name === 'NotAllowedError' || name === 'SecurityError') return 'refused';
  return name === 'NotFoundError' ? 'missing' : 'busy';
}

/** De 0 à 255. L'oreille entend mieux les petits bruits que ne le dit leur mesure. */
function levelOf(wave: Float32Array): number {
  const power = wave.reduce((sum, value) => sum + value * value, 0) / wave.length;
  return Math.min(255, Math.round(255 * 1.6 * Math.sqrt(Math.sqrt(power))));
}

/** Le plus fort de chaque morceau, pour que tout tienne en quelques barres. */
function summarized(levels: number[]): number[] {
  return Array.from({ length: BARS }, (_, bar) => {
    const at = (bar: number) => Math.floor((bar * levels.length) / BARS);
    return Math.max(0, ...levels.slice(at(bar), Math.max(at(bar) + 1, at(bar + 1))));
  });
}
