interface Disposable {
  dispose(): void;
}
declare class Emitter {
  onChange(listener: () => void): Disposable;
  onTick(listener: () => void): () => void;
  onCount(listener: () => void): number;
  onDone(listener: () => void): void;
  subscribe(listener: () => void): { unsubscribe(): void };
  take(count: number): Emitter;
  once(listener: () => void): Disposable;
}
declare const emitter: Emitter;
declare function listener(): void;

emitter.onChange(listener);
emitter.onTick(listener);
emitter.onCount(listener);
emitter.onDone(listener);
emitter.take(1).onChange(listener);
emitter.once(listener);

export class Releasing {
  private own = new Emitter();
  private other = emitter;
  constructor() {
    emitter.onChange(listener);
    emitter.subscribe(listener);
    this.own.onChange(listener);
    this.other.onChange(listener);
    emitter.onCount(listener);
  }
  dispose() {}
}

export class NotReleasing {
  constructor() {
    emitter.onChange(listener);
  }
}

export class Destroyed {
  ngOnDestroy() {}
  start() {
    emitter?.onTick(listener);
    emitter.take(1).onTick(listener);
    emitter.onDone(listener);
  }
}

export function inFunction() {
  emitter.onChange(listener);
}
