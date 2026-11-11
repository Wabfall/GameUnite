/** Time since the last action (gamepad, keyboard, mouse, touch). */
export class Idle {
  private last: number;

  constructor(private now: () => number = () => Date.now()) {
    this.last = now();
  }

  touch(): void {
    this.last = this.now();
  }

  idleMs(): number {
    return this.now() - this.last;
  }
}

export function shouldStart(o: {
  idleMs: number;
  delayMin: number;
  playing: boolean;
  visible: boolean;
  running: boolean;
}): boolean {
  return o.delayMin > 0 && !o.playing && o.visible && !o.running && o.idleMs >= o.delayMin * 60_000;
}
