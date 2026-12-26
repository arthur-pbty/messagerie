//! Un micro et une caméra qui n'existent pas.

export function tone(sound: AudioContext): MediaStreamTrack {
  const [oscillator, output] = [sound.createOscillator(), sound.createMediaStreamDestination()];
  oscillator.connect(output);
  oscillator.start();
  return output.stream.getAudioTracks()[0]!;
}

export function picture(width = 320, height = 240): MediaStreamTrack {
  const canvas = Object.assign(document.createElement('canvas'), { width, height });
  const drawing = canvas.getContext('2d')!;
  const timer = setInterval(() => {
    if (track.readyState === 'ended') return clearInterval(timer);
    drawing.fillStyle = `hsl(${performance.now() % 360} 80% 50%)`;
    drawing.fillRect(0, 0, width, height);
  }, 50);
  const track = canvas.captureStream(20).getVideoTracks()[0]!;
  return track;
}
