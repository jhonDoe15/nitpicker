import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { realTemporaryDirectory } from '../../../../core/tooling/temporary-files.mts';
import {
  normalizedRelativePath,
  parseArguments,
  requiredString,
  validatedSnapshotRoot,
  validatedWorktreeRoot,
} from './arguments.mts';

const temporaryRoot = mkdtempSync(path.join(realTemporaryDirectory(), 'nitpicker-diff-'));
const baseRoot = path.join(temporaryRoot, 'base');
mkdirSync(baseRoot);
const plainFile = path.join(temporaryRoot, 'plain.txt');
writeFileSync(plainFile, 'x');

afterAll(() => {
  rmSync(temporaryRoot, { recursive: true, force: true });
});

function validArguments(overrides: Record<string, string> = {}): string[] {
  const values: Record<string, string> = {
    '--analyzer-name': 'static',
    '--kind': 'prettier',
    '--project-root': baseRoot,
    '--policy-root': baseRoot,
    '--tool-root': PACKAGE_ROOT,
    '--config': '.prettierrc',
    ...overrides,
  };
  return Object.entries(values).flat();
}

describe('static check argument parsing', () => {
  it('parses a complete argument list with defaults', () => {
    expect(parseArguments([...validArguments(), '--pattern', 'src\\a.ts'])).toEqual({
      analyzerName: 'static',
      kind: 'prettier',
      projectRoot: baseRoot,
      policyRoot: baseRoot,
      toolRoot: PACKAGE_ROOT,
      liveProjectRoot: PACKAGE_ROOT,
      configRelativePath: '.prettierrc',
      ignoreRelativePath: undefined,
      includeOnly: undefined,
      exclude: undefined,
      patterns: ['src/a.ts'],
    });
  });

  it('parses optional arguments', () => {
    const options = parseArguments(
      validArguments({
        '--live-project-root': baseRoot,
        '--ignore-path': './.prettierignore',
        '--include-only': 'a',
        '--exclude': 'b',
      }),
    );
    expect([
      options.liveProjectRoot,
      options.ignoreRelativePath,
      options.includeOnly,
      options.exclude,
    ]).toEqual([baseRoot, '.prettierignore', 'a', 'b']);
  });

  it('rejects unknown arguments', () => {
    expect(() => parseArguments([...validArguments(), '--bogus', 'x'])).toThrow(
      'Unknown static-check adapter argument: --bogus',
    );
  });

  it('rejects an argument without a value', () => {
    expect(() => parseArguments([...validArguments(), '--exclude'])).toThrow(
      '--exclude requires a value',
    );
  });

  it('rejects unsupported kinds', () => {
    expect(() => parseArguments(validArguments({ '--kind': 'other' }))).toThrow(
      'Unsupported static check: other',
    );
  });

  it('rejects a tool root that is not this checkout', () => {
    expect(() => parseArguments(validArguments({ '--tool-root': baseRoot }))).toThrow(
      '--tool-root must be the project checkout containing this adapter',
    );
  });

  it('rejects a live project root that is not a directory', () => {
    expect(() => parseArguments(validArguments({ '--live-project-root': plainFile }))).toThrow(
      '--live-project-root must be a directory',
    );
  });

  it('rejects patterns leaving the snapshot', () => {
    expect(() => parseArguments([...validArguments(), '--pattern', '../x'])).toThrow(
      '--pattern must stay within the analyzed snapshot',
    );
  });

  it('rejects a missing required value', () => {
    expect(() => parseArguments(validArguments({ '--analyzer-name': '' }))).toThrow(
      '--analyzer-name must be a non-empty string',
    );
  });
});

describe('snapshot root validation', () => {
  it('accepts the tool checkout as a snapshot root but not as a worktree root', () => {
    expect(validatedSnapshotRoot(PACKAGE_ROOT, '--root')).toBe(PACKAGE_ROOT);
    expect(() => validatedWorktreeRoot(PACKAGE_ROOT, '--root')).toThrow(
      '--root must be inside a generated quality-diff worktree',
    );
  });

  it('rejects the temporary directory itself and unnamed worktrees', () => {
    const unnamed = path.join(temporaryRoot, 'other');
    mkdirSync(unnamed);
    expect(() => validatedWorktreeRoot(realTemporaryDirectory(), '--root')).toThrow(
      '--root must be inside a generated quality-diff worktree',
    );
    expect(() => validatedWorktreeRoot(unnamed, '--root')).toThrow(
      '--root must be inside a generated quality-diff worktree',
    );
    expect(() => validatedWorktreeRoot(temporaryRoot, '--root')).toThrow(
      '--root must be inside a generated quality-diff worktree',
    );
  });

  it('accepts reusable head checkouts under the configured XDG_CACHE_HOME', () => {
    const cache = mkdtempSync(path.join(realTemporaryDirectory(), 'nitpicker-arg-cache-'));
    const reusable = path.join(
      cache,
      'nitpicker',
      'head-checkouts',
      '0123456789abcdef',
      'nitpicker-diff-head',
      'head',
    );
    mkdirSync(reusable, { recursive: true });
    try {
      expect(validatedWorktreeRoot(reusable, '--root', { XDG_CACHE_HOME: cache })).toBe(reusable);
    } finally {
      rmSync(cache, { recursive: true, force: true });
    }
  });
});

describe('relative path helpers', () => {
  it('rejects relative paths that escape their place', () => {
    expect(() => normalizedRelativePath('../x', '--config')).toThrow(
      '--config must stay within the analyzed snapshot',
    );
  });

  it('rejects non-string values', () => {
    expect(() => requiredString(1, 'value')).toThrow('value must be a non-empty string');
  });
});
