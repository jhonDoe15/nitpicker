import { chmodSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { createGoAnalyzers } from './go-analyzer.mts';

const { temporaryRoot } = useGitFixtures();

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the Go analyzer invocation', () => {
  const [analyzer] = createGoAnalyzers();

  function argumentsWith(baselineMovesFile: string | undefined) {
    return analyzer?.createInvocation({
      projectRoot: '/project',
      toolRoot: '/tool',
      ...(baselineMovesFile === undefined ? {} : { baselineMovesFile }),
    }).args;
  }

  it('starts the small entry with the Go command', () => {
    const [entry = '', command] = argumentsWith(undefined) ?? [];

    expect(path.basename(entry)).toMatch(/^bin\.m[jt]s$/u);
    expect(command).toBe('go-analyzer');
  });

  it('passes the moved files on when there are any', () => {
    expect(argumentsWith('moves.json')?.slice(-2)).toEqual(['--baseline-moves-file', 'moves.json']);
    expect(argumentsWith(undefined)).not.toContain('--baseline-moves-file');
  });
});

describe.skipIf(process.platform === 'win32')('the Go version in the cache key', () => {
  it('says the cgo setup is unknown when go env fails', () => {
    const bin = temporaryRoot('go-bin-');
    writeFileSync(path.join(bin, 'go'), '#!/bin/sh\n[ "$1" = version ] && echo go9\n');
    chmodSync(path.join(bin, 'go'), 0o755);
    vi.stubEnv('PATH', bin);
    expect(createGoAnalyzers()[0]?.resolveVersion(bin)).toBe(
      'go9 cgo=unknown gofumpt@v0.12.0 goimports@v0.52.0 deadcode@v0.52.0',
    );
  });
});
