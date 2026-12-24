export interface Reader {
  read(): void;
  peek(): void;
  skip(): void;
  close(): void;
}

export class FileReader implements Reader {
  read(): void {}
  peek(): void {}
  skip(): void {}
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
