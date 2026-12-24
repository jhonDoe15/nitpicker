import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingUrl,
} from '../../../shared/messages/troubleshooting.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { runStaticCheck } from './static-checks-runner.mts';
import type { StaticCheckOptions } from './static-checks/arguments.mts';

const { temporaryRoot } = useGitFixtures();
const RUNNER = fileURLToPath(new URL('./static-checks-runner.mts', import.meta.url));
const TROUBLESHOOTING = textOf(troubleshootingUrl(TROUBLESHOOTING_ANCHORS.typescriptToolFails));
const ARCHITECTURE = 'architecture';

function optionsOf(
  kind: string,
  patterns: readonly string[],
  projectRoot: string = PACKAGE_ROOT,
): StaticCheckOptions {
  return {
    analyzerName: kind,
    kind,
    projectRoot,
    policyRoot: PACKAGE_ROOT,
    toolRoot: PACKAGE_ROOT,
    liveProjectRoot: PACKAGE_ROOT,
    configRelativePath: 'tsconfig.json',
    ignoreRelativePath: undefined,
    includeOnly: undefined,
    exclude: undefined,
    patterns,
  };
}

function snapshotRoot(): string {
  const root = path.join(temporaryRoot('nitpicker-diff-'), 'head');
  writeFiles(root, { 'notes.txt': 'empty\n' });
  return root;
}

describe('the static check kinds', () => {
  it('runs prettier and architecture through their own checks', async () => {
    await expect(runStaticCheck(optionsOf('prettier', []), {})).rejects.toThrow(
      'Prettier requires at least one --pattern',
    );
    await expect(runStaticCheck(optionsOf(ARCHITECTURE, []), {})).rejects.toThrow(
      'Architecture requires at least one --pattern',
    );
  });

  it('reports no architecture finding where none of the patterns exists', async () => {
    const root = path.join(temporaryRoot('nitpicker-diff-'), 'head');
    writeFiles(root, { 'src/a.ts': 'export const a = 1;\n' });

    await expect(runStaticCheck(optionsOf(ARCHITECTURE, ['lib'], root), {})).resolves.toEqual([]);
  });

  it('runs typecheck against the live project', async () => {
    await expect(
      runStaticCheck(optionsOf('typecheck', ['src'], snapshotRoot()), {}),
    ).resolves.toEqual([]);
  });

  it('rejects a kind it does not know', async () => {
    await expect(runStaticCheck(optionsOf('lint', []), {})).rejects.toThrow(
      'Unsupported static check: lint',
    );
  });
});

describe('the static check process entry', () => {
  const argv = process.argv;
  const exitCode = process.exitCode;

  afterEach(() => {
    process.argv = argv;
    process.exitCode = exitCode;
    vi.restoreAllMocks();
  });

  async function runAsEntry(args: readonly string[]): Promise<string> {
    const written: string[] = [];
    vi.spyOn(process.stdout, 'write').mockImplementation((chunk: unknown) => {
      written.push(String(chunk));
      return true;
    });
    vi.spyOn(process.stderr, 'write').mockImplementation((chunk: unknown) => {
      written.push(String(chunk));
      return true;
    });
    process.argv = [process.execPath, RUNNER, ...args];
    vi.resetModules();
    await import('./static-checks-runner.mts');
    return written.join('');
  }

  it('reports a failed run through the exit code', async () => {
    const text = await runAsEntry(['--kind', 'lint']);

    expect([process.exitCode, text]).toEqual([
      2,
      `Static quality adapter failed: Unsupported static check: lint. See ${TROUBLESHOOTING}\n`,
    ]);
  });

  it('leaves the exit code alone after a clean run', async () => {
    const root = snapshotRoot();
    const text = await runAsEntry([
      ...['--analyzer-name', ARCHITECTURE, '--kind', ARCHITECTURE],
      ...['--project-root', root, '--policy-root', PACKAGE_ROOT, '--tool-root', PACKAGE_ROOT],
      ...['--config', '.dependency-cruiser.json', '--pattern', 'src'],
    ]);

    expect([process.exitCode, text]).toEqual([exitCode, '{"findings":[]}\n']);
  });
});
