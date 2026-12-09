interface IDisposable {
  dispose(): void;
}
interface Subscription {
  unsubscribe(): void;
}
declare const store: { subscribe(l: () => void): () => void; getState(): number };
declare const events: {
  on(name: string, l: () => void): typeof events;
  onChange(l: () => void): IDisposable;
};
declare const stream: {
  subscribe(l: () => void): Subscription;
  pipe(...o: number[]): { subscribe(l: () => void): Subscription };
};
declare const history: { listen(l: () => void): () => void; setTitle(t: string): () => void };
declare function registerFlush(key: string, f: () => void): () => void;
declare function take(n: number): number;

export function Returned() {
  useEffect(() => store.subscribe(() => {}), []);
  useEffect(() => {
    const off = store.subscribe(() => {});
    return () => off();
  }, []);
  useEffect(() => {
    registerFlush('items', () => {});
    events.on('x', () => {});
    stream.pipe(take(1)).subscribe(() => {});
  }, []);
  return null;
}

export function Dropped() {
  useEffect(() => {
    store.subscribe(() => {});
    events.onChange(() => {});
  }, []);
  useEffect(() => {
    stream.subscribe(() => {});
    store?.subscribe(() => {});
    const off = history.listen(() => {});
  }, []);
  useEffect(function () {
    if (store) {
      history.listen(() => {});
    }
  }, []);
  return null;
}
