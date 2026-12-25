//! La sonnerie, jouée par l'app elle-même. Si le navigateur interdit le son avant un
//! premier geste, il ne se passe rien : le panneau et le titre de l'onglet suffisent.

type Note = { hertz: number; at: number; lasts: number };

const TUNES = {
  /** Quelqu'un nous appelle. */
  incoming: {
    every: 2.6,
    volume: 0.22,
    notes: [
      { hertz: 659, at: 0, lasts: 0.5 },
      { hertz: 880, at: 0.18, lasts: 0.5 },
      { hertz: 1_109, at: 0.36, lasts: 0.9 },
      { hertz: 880, at: 0.9, lasts: 0.9 },
    ],
  },
  /** Ça sonne chez l'autre. */
  outgoing: { every: 4, volume: 0.05, notes: [{ hertz: 440, at: 0, lasts: 1.4 }] },
} satisfies Record<string, { every: number; volume: number; notes: Note[] }>;

/** Rend de quoi arrêter. */
export function ring(tune: keyof typeof TUNES): () => void {
  const { every, volume, notes } = TUNES[tune];
  const sound = new AudioContext();
  const play = () => {
    for (const { hertz, at, lasts } of notes) {
      const start = sound.currentTime + at;
      const [note, level] = [new OscillatorNode(sound, { frequency: hertz }), sound.createGain()];
      level.gain.setValueAtTime(0, start);
      level.gain.linearRampToValueAtTime(volume, start + 0.02);
      level.gain.exponentialRampToValueAtTime(0.0001, start + lasts);
      note.connect(level).connect(sound.destination);
      note.start(start);
      note.stop(start + lasts);
    }
  };
  play();
  const timer = setInterval(() => sound.state === 'running' && play(), 1_000 * every);
  return () => {
    clearInterval(timer);
    void sound.close();
  };
}
