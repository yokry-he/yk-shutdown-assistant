const cache = new Map<string, HTMLAudioElement>();
let format: "ogg" | "mp3" | null = null;

function preferredFormat(): "ogg" | "mp3" {
  if (format) return format;
  const probe = document.createElement("audio");
  const ogg = probe.canPlayType('audio/ogg; codecs="opus"') || probe.canPlayType('audio/ogg; codecs="vorbis"');
  format = ogg ? "ogg" : "mp3";
  return format;
}

export function soundSrc(id: string, base = "/sounds") {
  const clean = id.replace(/\.(ogg|mp3)$/i, "");
  return `${base}/${clean}.${preferredFormat()}`;
}

export function playSound(id: string, volume: number, enabled = true, base = "/sounds") {
  if (!enabled || volume <= 0 || typeof Audio === "undefined") return;
  const src = soundSrc(id, base);
  let audio = cache.get(src);
  if (!audio) {
    audio = new Audio(src);
    cache.set(src, audio);
  }
  audio.volume = Math.min(1, Math.max(0, volume / 100));
  audio.currentTime = 0;
  void audio.play().catch(() => {});
}

export function warningCue(soundId: string, isLast: boolean) {
  if (soundId === "warn-1min") return "warn-1min";
  if (isLast && (soundId === "chime" || soundId === "")) return "warn-1min";
  return soundId || "chime";
}
