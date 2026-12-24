import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { temporaryProjectMaker } from '../../core/test-support/temporary-roots.mts';
import { generateChecks } from '../gen-checks.mts';

const project = temporaryProjectMaker('gen-checks-');

function upperCased(text: string) {
  const root = project({ 'a.md': text });
  const file = path.join(root, 'a.md');
  const write = vi.fn<(line: string) => void>();
  const files = [{ file, generate: (content: string) => content.toUpperCase() }];
  return {
    file,
    write,
    run: (args: readonly string[]) => generateChecks(args, files, { write }),
  };
}

describe('npm run gen:checks', () => {
  it('rewrites each generated file', () => {
    const { run, file } = upperCased('a\n');

    expect(run([])).toBe(0);
    expect(readFileSync(file, 'utf8')).toBe('A\n');
  });

  it('with --check, names a stale file and leaves it', () => {
    const { run, file, write } = upperCased('a\n');

    expect(run(['--check'])).toBe(1);
    expect(write).toHaveBeenCalledExactlyOnceWith(`Stale (run npm run gen:checks): ${file}\n`);
    expect(readFileSync(file, 'utf8')).toBe('a\n');
  });

  it('with --check, passes a current file', () => {
    const { run, write } = upperCased('A\n');

    expect(run(['--check'])).toBe(0);
    expect(write).not.toHaveBeenCalled();
  });
});
