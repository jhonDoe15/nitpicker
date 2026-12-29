import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import {
  finding,
  findingLine,
  policy,
} from '../../diff/execution/test-support/analyzer-findings.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { writeFiles, type FileMap } from '../../diff/git/test-support/fixture-files.mts';
import { fakeAnalyzer, useCliFixtures } from '../../command/test-support/cli-harness.mts';

const { createRepository, makeOutputRoot, makeTemporaryRoot, runCli } =
  useCliFixtures(nitpickerCli);

function setup() {
  const repository = createRepository({
    'quality-policy.json': policy(),
    'src/main/clean.ts': 'export const clean = true;\n',
  });
  writeFiles(repository.root, {
    'src/main/added.ts': findingLine(finding({ identity: 'added-finding' })),
  });
  const cacheDirectory = makeTemporaryRoot('nitpicker-quick-head-cache-');
  return async (flags: readonly string[]) => {
    const output = captureOutput();
    const outputRoot = makeOutputRoot();
    const all = flags.includes('--all');
    const analyzer = fakeAnalyzer('structure');
    const createInvocation = vi.fn(analyzer.createInvocation);
    const exitCode = await runCli({
      arguments_: [
        ...(all ? [] : ['--base', repository.baseRef]),
        '--output',
        outputRoot,
        ...flags,
      ],
      environment: { NITPICKER_CACHE_DIR: cacheDirectory, NO_COLOR: '1' },
      currentProjectRoot: repository.root,
      analyzers: [
        {
          ...analyzer,
          reportedTools: ['fake-quality-analyzer'],
          createInvocation,
        },
      ],
      stdout: output.stdout,
      stderr: output.stderr,
      progress: output.stderr,
    });
    const newFindings = listOf(
      parseJson(
        readFileSync(path.join(outputRoot, all ? 'findings.json' : 'new-findings.json'), 'utf8'),
      ),
    );
    return {
      exitCode,
      calls: createInvocation.mock.calls.length,
      progress: output.stderrText
        .split('\n')
        .filter(Boolean)
        .map((line) => line.replace(` (${cacheDirectory}; use --no-cache to rerun)`, '')),
      newFindings: newFindings.map((entry) => textOf(fieldOf(entry, 'identity'))),
      writeHead: (files: FileMap) => {
        writeFiles(repository.root, files);
      },
    };
  };
}

describe('the head side of a quick run in the findings cache', () => {
  it('reuses the head findings of an unchanged tree and runs again once the tree changes', async () => {
    const run = setup();
    await run(['--quick']);

    const repeated = await run(['--quick']);
    repeated.writeHead({
      'src/main/other.ts': findingLine(finding({ identity: 'other-finding' })),
    });
    const changed = await run(['--quick']);

    expect(repeated.progress).toEqual([
      'nitpicker: base 1 analyzer cached',
      'nitpicker: head 1 analyzer cached',
    ]);
    expect([repeated.exitCode, repeated.newFindings]).toEqual([1, ['added-finding']]);
    expect(changed.progress).toEqual([
      'nitpicker: base 1 analyzer cached',
      'nitpicker: head: running 1 analyzer',
    ]);
    expect(changed.newFindings.toSorted((a, b) => a.localeCompare(b))).toEqual([
      'added-finding',
      'other-finding',
    ]);
  });

  it('reuses a quick snapshot only for the same tree and leaves full runs independent', async () => {
    const run = setup();
    const flags = ['--all', '--quick'];
    const first = await run(flags);
    const repeated = await run(flags);

    expect(first.calls).toBeGreaterThan(0);
    expect(repeated.calls).toBe(0);
    expect(repeated.progress).toContain('nitpicker: head 1 analyzer cached');
    expect([repeated.exitCode, repeated.newFindings]).toEqual([1, ['added-finding']]);
    expect((await run([...flags, '--no-cache'])).calls).toBeGreaterThan(0);
    expect((await run(['--all'])).calls).toBeGreaterThan(0);
    expect((await run(['--all'])).calls).toBeGreaterThan(0);
    expect((await run(flags)).calls).toBe(0);

    repeated.writeHead({
      'src/main/added.ts': findingLine(finding({ identity: 'changed-finding' })),
    });
    const changed = await run(flags);
    expect(changed.calls).toBeGreaterThan(0);
    expect(changed.newFindings).toEqual(['changed-finding']);
  });

  it('never caches the head of a full run', async () => {
    const run = setup();
    await run(['--quick']);

    expect((await run([])).progress).toEqual([
      'nitpicker: base 1 analyzer cached',
      'nitpicker: head: running 1 analyzer',
    ]);
  });
});
