//! Un seul son à la fois dans toute l'app.

let playing: HTMLMediaElement | undefined;

/** À appeler quand celui-ci commence. */
export function playAlone(media: HTMLMediaElement): void {
  if (playing !== media) silence();
  playing = media;
}

export function silence(): void {
  playing?.pause();
  playing = undefined;
}
