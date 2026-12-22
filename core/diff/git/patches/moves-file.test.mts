import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { readMovesFile } from '../../../../shared/rules/facts/baseline.mts';
import { withMovesFile } from './moves-file.mts';

describe('moves file', () => {
  it('hands the moves to the operation as a file, which is gone afterwards', async () => {
    const moves = new Map([
      ['src/old.ts', 'src/new.ts'],
      ['src/a/x.ts', 'src/b/x.ts'],
    ]);
    const handed = await withMovesFile(moves, (movesFile) =>
      Promise.resolve({ movesFile, moves: readMovesFile(movesFile) }),
    );

    expect(handed.moves).toEqual(moves);
    expect(existsSync(handed.movesFile ?? '')).toBe(false);
  });

  it('writes no file when nothing moved, and reads no file as no moves', async () => {
    expect(
      await withMovesFile(new Map(), (movesFile) => Promise.resolve(movesFile)),
    ).toBeUndefined();
    expect(readMovesFile(undefined)).toEqual(new Map());
  });

  it('removes the file when the operation throws', async () => {
    const seen: (string | undefined)[] = [];

    await expect(
      withMovesFile(new Map([['a.ts', 'b.ts']]), (movesFile) => {
        seen.push(movesFile);
        return Promise.reject(new Error('stop'));
      }),
    ).rejects.toThrow('stop');
    expect(seen).toHaveLength(1);
    expect(existsSync(String(seen[0]))).toBe(false);
  });
});
