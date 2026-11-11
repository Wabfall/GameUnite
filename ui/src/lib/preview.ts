import { mediaUrl } from "./media";

/** One preview video at a time (spec §7.4): start after a delay, fade the sound in and out. */
export class PreviewPlayer {
  private forId: number | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private fade: ReturnType<typeof setInterval> | undefined;
  private on = false;

  constructor(
    private video: HTMLVideoElement,
    private onChange: (playing: boolean) => void,
  ) {
    video.addEventListener("playing", () => {
      if (this.forId === null) return;
      this.on = true;
      onChange(true);
      if (!video.muted) this.fadeTo(0.7);
    });
    video.addEventListener("ended", () => {
      this.on = false;
      onChange(false);
    });
  }

  play(id: number, delay: number, sound: boolean): void {
    if (this.forId === id) return;
    this.stop();
    this.forId = id;
    this.timer = setTimeout(() => {
      if (this.forId !== id) return;
      const v = this.video;
      v.src = mediaUrl(id, "video");
      v.muted = !sound;
      v.volume = 0;
      v.play()?.catch(() => {
        v.muted = true;
        v.play()?.catch(() => {});
      });
    }, delay);
  }

  stop(): void {
    clearTimeout(this.timer);
    this.forId = null;
    if (!this.on && this.video.paused) return;
    this.on = false;
    this.onChange(false);
    this.fadeTo(0);
    setTimeout(() => {
      if (!this.on) this.video.pause();
    }, 700);
  }

  setSound(on: boolean): void {
    const v = this.video;
    if (v.paused) return;
    v.muted = !on;
    if (on) this.fadeTo(0.7);
  }

  release(): void {
    this.stop();
    this.video.removeAttribute("src");
    this.video.load();
  }

  private fadeTo(to: number): void {
    clearInterval(this.fade);
    const v = this.video;
    this.fade = setInterval(() => {
      const d = to - v.volume;
      if (Math.abs(d) < 0.05) {
        v.volume = to;
        clearInterval(this.fade);
      } else {
        v.volume = Math.min(1, Math.max(0, v.volume + Math.sign(d) * 0.05));
      }
    }, 50);
  }
}
