//! Le micro et la caméra.

export type MicrophoneProblem = 'refused' | 'missing' | 'busy';
export type Facing = 'user' | 'environment';
export type Media = { micro: MediaStreamTrack; camera: MediaStreamTrack | null };

const VIDEO = { width: { ideal: 1_280 }, height: { ideal: 720 }, frameRate: { max: 30 } };

/** Une seule question pour les deux. Sans caméra, le micro suffit : `camera` est `null`. */
export async function openMedia(withCamera: boolean): Promise<Media> {
  if (withCamera) {
    const both = await opened({ audio: true, video: { ...VIDEO, facingMode: 'user' } });
    if (both) return { micro: both.getAudioTracks()[0]!, camera: both.getVideoTracks()[0]! };
  }
  return { micro: await openMicrophone(), camera: null };
}

/** Rejette avec un `MicrophoneProblem`. */
export async function openMicrophone(): Promise<MediaStreamTrack> {
  try {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    return stream.getAudioTracks()[0]!;
  } catch (error) {
    throw problemOf(error);
  }
}

/** `null` si elle est refusée, absente ou prise. */
export const openCamera = (facing: Facing) => openVideo({ facingMode: facing });

/** Celle-ci, et aucune autre. */
export const openThisCamera = (id: string) => openVideo({ deviceId: { exact: id } });

async function openVideo(which: MediaTrackConstraints): Promise<MediaStreamTrack | null> {
  const stream = await opened({ video: { ...VIDEO, ...which } });
  return stream?.getVideoTracks()[0] ?? null;
}

const opened = (constraints: MediaStreamConstraints): Promise<MediaStream | null> =>
  // Absent hors d'une page sûre.
  Promise.resolve(navigator.mediaDevices?.getUserMedia(constraints) ?? null).catch(() => null);

export function problemOf(error: unknown): MicrophoneProblem {
  const name = error instanceof DOMException ? error.name : '';
  if (name === 'NotAllowedError' || name === 'SecurityError') return 'refused';
  return name === 'NotFoundError' ? 'missing' : 'busy';
}
