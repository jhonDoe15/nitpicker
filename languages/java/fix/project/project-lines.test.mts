import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { projectLines } from './project-lines.mts';

const roots: string[] = [];

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('projectLines', () => {
  it('cannot answer for a directory that is not a git repository', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-project-lines-'));
    roots.push(root);
    writeFileSync(path.join(root, 'A.java'), 'class A {}\n');
    vi.stubEnv('GIT_CONFIG_GLOBAL', '/dev/null');
    vi.stubEnv('GIT_CEILING_DIRECTORIES', tmpdir());

    expect(projectLines(root, { pattern: 'class', files: ['A.java'] })).toBeUndefined();
  });
});
