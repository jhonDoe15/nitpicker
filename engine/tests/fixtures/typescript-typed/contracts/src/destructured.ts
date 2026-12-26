export interface Reader {
  read(): void;
  peek(): void;
  skip(): void;
  quoted(): void;
  computed(): void;
  assigned(): void;
  looped(): void;
  nested(): void;
  listed(): void;
  inSet(): void;
  inMap(): void;
  inIterable(): void;
  inUnion(): void;
  close(): void;
}

export class FileReader implements Reader {
  read(): void {}
  peek(): void {}
  skip(): void {}
  quoted(): void {}
  computed(): void {}
  assigned(): void {}
  looped(): void {}
  nested(): void {}
  listed(): void {}
  inSet(): void {}
  inMap(): void {}
  inIterable(): void {}
  inUnion(): void {}
  close(): void {}
}

export function readOne({ read }: Reader): void {
  read();
}

export function peekAll(readers: Reader[]): void {
  for (const { peek } of readers) {
    peek();
  }
}

export function skipInner({ inner: { skip: next } }: { inner: Reader }): void {
  next();
}

export function readKeys({ 'quoted': first, ['computed']: second }: Reader): void {
  first();
  second();
}

export function readAssigned(reader: Reader, readers: Reader[], named: { inner?: Reader }): void {
  let assigned, run;
  ({ assigned } = reader);
  assigned();
  for ({ looped: run } of readers) {
    run();
  }
  ({ inner: { nested: run } = reader } = named);
  run();
  [, { listed: run }] = readers;
  run();
}

type Entry = [number, Reader] | [string, Reader];

export function readCollections(set: Set<Reader>, map: Map<string, Reader>, all: Iterable<Reader>, entry: Entry): void {
  let run;
  for ({ inSet: run } of set) {
    run();
  }
  for ([, { inMap: run }] of map) {
    run();
  }
  for ({ inIterable: run } of all) {
    run();
  }
  [, { inUnion: run }] = entry;
  run();
}

export function writeLiteral(run: () => void): unknown {
  let held: unknown;
  held = { close: run };
  return held;
}
