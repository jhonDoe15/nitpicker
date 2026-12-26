import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { withLeasedFolder } from './leased-folder.mts';

const temporaryRoot = temporaryRootMaker('rust-leased-');
const PART = 'rust-tests';

function heldByAnotherRun(folder: string): void {
  writeFileSync(`${folder}.${PART}.lock`, `${String(process.ppid)}\n`);
}

describe('withLeasedFolder', () => {
  it('gives the folder itself, and gives it back when the operation fails', () => {
    const head = path.join(temporaryRoot(), 'head');

    expect(() =>
      withLeasedFolder(head, PART, (folder) => {
        throw new Error(
          `failed in ${folder}, locked: ${String(existsSync(`${head}.${PART}.lock`))}`,
        );
      }),
    ).toThrow(new Error(`failed in ${head}, locked: true`));
    expect(existsSync(`${head}.${PART}.lock`)).toBe(false);
  });

  it('gives a numbered folder while the same part of another run is in the first one', () => {
    const head = path.join(temporaryRoot(), 'head');
    heldByAnotherRun(head);

    expect(withLeasedFolder(head, PART, (folder) => folder)).toBe(`${head}-2`);
    expect(withLeasedFolder(head, 'mutation', (folder) => folder)).toBe(head);
  });

  it('moves on when another process is taking over the lock', () => {
    const head = path.join(temporaryRoot(), 'head');
    writeFileSync(`${head}.${PART}.lock`, '0\n');
    writeFileSync(`${head}.${PART}.lock.steal`, `${String(process.ppid)}\n`);

    expect(withLeasedFolder(head, PART, (folder) => folder)).toBe(`${head}-2`);
  });

  it('refuses to wait for more runs than a machine can hold', () => {
    const head = path.join(temporaryRoot(), 'head');
    heldByAnotherRun(head);
    for (const run of Array.from({ length: 31 }, (_, index) => index + 2)) {
      heldByAnotherRun(`${head}-${String(run)}`);
    }

    expect(() => withLeasedFolder(head, PART, (folder) => folder)).toThrow(
      new Error(`32 runs already build in ${head}`),
    );
  });

  it('uses the folder without a lock where no lock can be made', () => {
    const head = path.join(temporaryRoot(), 'head');

    expect(withLeasedFolder(head, 'missing/part', (folder) => folder)).toBe(head);
  });
});
