import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach } from 'vitest';

export function temporaryRoots(): string[] {
  const created: string[] = [];
  afterEach(() => {
    for (const directory of created.splice(0)) {
      rmSync(directory, { recursive: true, force: true });
    }
  });
  return created;
}

export function rootsRemovedAfterAll(): string[] {
  const created: string[] = [];
  afterAll(() => {
    for (const directory of created.splice(0)) {
      rmSync(directory, { recursive: true, force: true });
    }
  });
  return created;
}

export function realDirectoryMaker(
  after: (remove: () => void) => void,
): (prefix: string) => string {
  const created: string[] = [];
  after(() => {
    for (const directory of created.splice(0)) {
      rmSync(directory, { recursive: true, force: true });
    }
  });
  return (prefix) => {
    const directory = realpathSync(mkdtempSync(path.join(tmpdir(), prefix)));
    created.push(directory);
    return directory;
  };
}
