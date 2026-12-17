export type SaveState = 'saved' | 'waiting' | 'failed';

const PAUSE = 700;

/** Saves what is being written after each pause, one request at a time, always the latest. */
export class Autosave<Content> {
  #timer: ReturnType<typeof setTimeout> | undefined;
  #waiting: { content: Content } | null = null;
  #running: Promise<boolean> = Promise.resolve(true);
  readonly #save: (content: Content) => Promise<unknown>;
  readonly #onState: (state: SaveState) => void;

  constructor(save: (content: Content) => Promise<unknown>, onState: (state: SaveState) => void) {
    this.#save = save;
    this.#onState = onState;
  }

  schedule(content: Content) {
    this.#waiting = { content };
    this.#onState('waiting');
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => void this.flush(), PAUSE);
  }

  /** Saves now. Resolves to false if that failed; the content is then kept for the next try. */
  flush(): Promise<boolean> {
    clearTimeout(this.#timer);
    this.#running = this.#running.then(async () => {
      const next = this.#waiting;
      if (!next) return true;
      this.#waiting = null;
      try {
        await this.#save(next.content);
        if (!this.#waiting) this.#onState('saved');
        return true;
      } catch {
        this.#waiting ??= next;
        this.#onState('failed');
        return false;
      }
    });
    return this.#running;
  }

  /** Forgets what was not saved yet. */
  cancel() {
    clearTimeout(this.#timer);
    this.#waiting = null;
  }
}
