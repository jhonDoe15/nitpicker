import { createHash } from 'node:crypto';
import { realpathSync } from 'node:fs';
import path from 'node:path';
import { expect } from 'vitest';

export function expectInstalledWorktrees(output: string, root: string, cache: string): void {
  const consumer = realpathSync(root);
  const hash = createHash('sha256').update(consumer).digest('hex').slice(0, 16);
  const retained = path.join(
    realpathSync(cache),
    'nitpicker/head-checkouts',
    hash,
    'nitpicker-diff-head/head',
  );
  const records = output
    .trim()
    .split(/\n\n/u)
    .map((record) => record.split('\n'));
  const registrations = records.map((record) => ({
    path: record[0],
    state: record.filter((line) => !line.startsWith('HEAD ') && !line.startsWith('worktree ')),
  }));
  expect(registrations).toEqual([
    { path: `worktree ${consumer}`, state: ['branch refs/heads/feature'] },
    { path: `worktree ${retained}`, state: ['detached'] },
  ]);
}
