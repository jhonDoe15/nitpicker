import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { realTemporaryDirectory } from '../../../core/tooling/temporary-files.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingUrl,
} from '../../../shared/messages/troubleshooting.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { hostedRun } from './entry-points-runner.mts';

const RUNNER = fileURLToPath(new URL('./entry-points-runner.mts', import.meta.url));
const FAILURE = `Entry-point differential adapter failed: --source-root is required. See ${textOf(
  troubleshootingUrl(TROUBLESHOOTING_ANCHORS.typescriptToolFails),
)}\n`;

describe('the entry-point adapter run', () => {
  it('reports a missing source root on the error stream', async () => {
    const written: string[] = [];
    const output = {
      stdout: { write: (text: string) => written.push(`out:${text}`) },
      stderr: { write: (text: string) => written.push(`err:${text}`) },
    };

    expect(await hostedRun([], output)).toBe(2);
    expect(written).toEqual([`err:${FAILURE}`]);
  });
});

describe('the entry-point adapter run on a snapshot', () => {
  const worktree = mkdtempSync(path.join(realTemporaryDirectory(), 'nitpicker-diff-'));
  const head = path.join(worktree, 'head');
  mkdirSync(path.join(head, 'src'), { recursive: true });
  writeFileSync(path.join(head, 'package.json'), '{"name":"p","type":"module"}\n');
  writeFileSync(path.join(head, 'src', 'a.ts'), 'export const a = 1;\n');

  afterAll(() => {
    rmSync(worktree, { recursive: true, force: true });
  });

  function argumentsFor(...sourceRoots: string[]): string[] {
    return [
      '--project-root',
      head,
      '--policy-root',
      PACKAGE_ROOT,
      '--tool-root',
      PACKAGE_ROOT,
      ...sourceRoots.flatMap((root) => ['--source-root', root]),
    ];
  }

  async function written(args: readonly string[]) {
    const out: string[] = [];
    const err: string[] = [];
    const output = {
      stdout: { write: (text: string) => out.push(text) },
      stderr: { write: (text: string) => err.push(text) },
    };
    const code = await hostedRun(args, output);
    return { code, err, out: out.join('') };
  }

  it('reports nothing for a source root the snapshot does not have', async () => {
    const result = await written(argumentsFor('missing'));

    expect([result.code, result.err]).toEqual([0, []]);
    expect(JSON.parse(result.out)).toEqual({ findings: [] });
  });

  it('reads the module graph of a source root the snapshot has', async () => {
    const result = await written(argumentsFor('src'));

    expect([result.code, result.err]).toEqual([0, []]);
    expect(JSON.parse(result.out)).toEqual({ findings: [] });
  });
});

describe('the entry-point adapter process entry', () => {
  const argv = process.argv;
  const exitCode = process.exitCode;

  afterEach(() => {
    process.argv = argv;
    process.exitCode = exitCode;
    vi.restoreAllMocks();
  });

  it('turns a failed run into the exit code', async () => {
    const written: string[] = [];
    vi.spyOn(process.stderr, 'write').mockImplementation((chunk: unknown) => {
      written.push(String(chunk));
      return true;
    });
    process.argv = [process.execPath, RUNNER];
    vi.resetModules();
    await import('./entry-points-runner.mts');

    expect([process.exitCode, written]).toEqual([2, [FAILURE]]);
  });
});
