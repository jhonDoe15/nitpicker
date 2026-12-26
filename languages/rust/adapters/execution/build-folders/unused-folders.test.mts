import { mkdirSync, readdirSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { useProjectFolder } from './unused-folders.mts';

const temporaryRoot = temporaryRootMaker('rust-unused-');
const DAY_MS = 24 * 60 * 60 * 1000;
const NOW = new Date('2026-06-15T12:00:00Z');
const USED = 'a'.repeat(16);
const RECENT = 'b'.repeat(16);
const OLD = 'c'.repeat(16);

function usedDaysAgo(folder: string, days: number): void {
  mkdirSync(path.join(folder, 'head'), { recursive: true });
  writeFileSync(path.join(folder, 'head', 'artifact'), '');
  const at = new Date(NOW.getTime() - days * DAY_MS);
  utimesSync(folder, at, at);
}

describe('useProjectFolder', () => {
  it('removes the build folders no run used for two weeks, and nothing else', () => {
    const root = temporaryRoot();
    usedDaysAgo(path.join(root, RECENT), 13);
    usedDaysAgo(path.join(root, OLD), 15);
    usedDaysAgo(path.join(root, `${'d'.repeat(16)}.unused`), 0);
    usedDaysAgo(path.join(root, 'debug'), 100);

    useProjectFolder(path.join(root, USED), root, NOW);

    expect(readdirSync(root).toSorted()).toEqual([USED, RECENT, 'debug']);
  });

  it('keeps the folder it is asked for, however old, and marks it as used', () => {
    const folder = path.join(temporaryRoot(), OLD);
    usedDaysAgo(folder, 100);

    useProjectFolder(folder, folder, NOW);

    expect(readdirSync(path.join(folder, 'head'))).toEqual(['artifact']);
    expect(statSync(folder).mtime).toEqual(NOW);
  });

  it('removes the folder of a checkout that is gone after a day', () => {
    const root = temporaryRoot();
    const builds = { [OLD]: path.join(root, 'gone'), [RECENT]: root, ['d'.repeat(16)]: '/gone' };
    for (const [name, source] of Object.entries(builds)) {
      usedDaysAgo(path.join(root, name), 0);
      writeFileSync(path.join(root, name, 'source-folder'), source);
      usedDaysAgo(path.join(root, name), name === 'd'.repeat(16) ? 0 : 2);
    }

    useProjectFolder(path.join(root, USED), root, NOW);

    expect(readdirSync(root).toSorted()).toEqual([USED, RECENT, 'd'.repeat(16)]);
  });

  it('removes nothing where no lock can be made', () => {
    const root = temporaryRoot();
    usedDaysAgo(path.join(root, OLD), 100);
    mkdirSync(path.join(root, 'folders.lock'));

    useProjectFolder(path.join(root, USED), root, NOW);

    expect(readdirSync(root).toSorted()).toEqual([USED, OLD, 'folders.lock']);
  });
});
