import { describe, expect, it } from 'vitest';
import { formatFindings, unformattedFiles } from './rustfmt-check.mts';
import type { ProcessResult, RustContext } from '../rust-types.mts';

function checked(projectRoot: string, result: ProcessResult) {
  const calls: (readonly string[])[] = [];
  const context: RustContext = {
    projectRoot,
    environment: {},
    spawn: (_program, args) => {
      calls.push(args);
      return result;
    },
    timeoutMs: 1000,
    targetDirectory: '/cache/head',
  };
  const files = unformattedFiles(context, { workspaceRoot: '/work', packages: [] });
  return { files, calls };
}

describe('unformattedFiles', () => {
  it('checks only the member package when the project is one package of a larger workspace', () => {
    const listed =
      '/work/crates/app/src/b.rs\n/work/crates/core/src/c.rs\n/work/crates/app/src/a.rs\n';

    expect(checked('/work/crates/app', { status: 1, stdout: listed, stderr: '' })).toEqual({
      files: ['src/a.rs', 'src/b.rs'],
      calls: [['fmt', '--check', '--message-format', 'short']],
    });
  });

  it('leaves a file that does not parse to the build', () => {
    const stderr = 'error: expected item, found `}`\n --> /work/src/lib.rs:3:1\n';

    expect(checked('/work', { status: 1, stdout: '', stderr }).files).toEqual([]);
  });

  it('fails a check that rustfmt could not finish', () => {
    expect(() => checked('/work', { status: 1, stdout: '', stderr: 'error: bad config' })).toThrow(
      Object.assign(new Error('cargo fmt exited 1:\nerror: bad config'), {
        rule: 'cargo-fmt-failed',
      }),
    );
  });
});

describe('formatFindings', () => {
  it('reports one enforceable format finding per file', () => {
    expect(
      formatFindings(['src/a.rs']).map(({ tool, rule, path, identity, classification }) => [
        tool,
        rule,
        path,
        identity,
        classification,
      ]),
    ).toEqual([['rustfmt', 'format', 'src/a.rs', 'format', 'enforceable']]);
  });
});
