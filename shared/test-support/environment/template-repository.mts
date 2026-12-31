import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll } from 'vitest';
import { environmentWithoutGit } from './git-free-environment.mts';

export function git(cwd: string, args: string[]): void {
  execFileSync('git', args, {
    cwd,
    env: { ...environmentWithoutGit(), GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' },
    timeout: 10_000,
  });
}

export function useTemplateRepository(prefix: string): (root: string) => void {
  const template = mkdtempSync(path.join(tmpdir(), prefix));
  beforeAll(() => {
    git(template, ['init', '-q']);
  });
  afterAll(() => {
    rmSync(template, { recursive: true, force: true });
  });
  return (root) => {
    cpSync(template, root, { recursive: true });
    git(root, ['add', '.']);
  };
}
