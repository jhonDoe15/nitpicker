import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fixWorkingTree } from '../run-fix.mts';
import { javaFixOptions } from '../../../languages/java/fix/test-support/fix-options.mts';
import {
  fakeJvmTools,
  type FakeJvmTools,
} from '../../../languages/java/fix/test-support/fake-jvm-tools.mts';
import {
  fixCache,
  GRADLE,
  JAVA,
  read,
  topic,
} from '../../../languages/java/fix/test-support/jvm-fix-harness.mts';
import type { FixInvocation } from '../typed/fix-types.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['java']);

type Executor = (invocation: FixInvocation) => unknown;

const FILE = `${JAVA}/A.java`;
const UNFORMATTED = 'package demo;\nclass  A {}\n';

function repository() {
  return topic(GRADLE, { [FILE]: UNFORMATTED });
}

function fix(
  root: string,
  tools: Pick<FakeJvmTools, 'executeFixCommand'> | { executeFixCommand: Executor },
  {
    analyzeFixes,
    recipes,
    dryRun = false,
  }: { analyzeFixes?: unknown; recipes?: unknown; dryRun?: boolean } = {},
) {
  return fixWorkingTree({
    ...javaFixOptions({
      root,
      executeFixCommand: tools.executeFixCommand,
      headPolicy: { exclude: [], conventions: { 'java.formatter': 'google' } },
      config: { preset: 'java' },
      analyzeFixes,
      recipes,
      cacheHome: fixCache(),
    }),
    dryRun,
  });
}

function endingBuild(end: { status: number | null; signal?: string; error?: Error }) {
  const tools = fakeJvmTools();
  return {
    calls: tools.calls,
    executeFixCommand: (invocation: FixInvocation) =>
      invocation.operation === 'error-prone-patch'
        ? { ...end, stdout: '', stderr: '' }
        : tools.executeFixCommand(invocation),
  };
}

describe('--fix when a tool is interrupted', () => {
  it.each([
    { status: 130 },
    { status: 143 },
    { status: null, signal: 'SIGINT' },
    { status: 3221225786 },
  ])('stops without writing when the build ends with $status $signal', async (reply) => {
    const created = repository();
    const tools = endingBuild(reply);

    await expect(fix(created.root, tools)).rejects.toThrow(
      '--fix stopped: error-prone-patch was interrupted',
    );

    expect(read(created, FILE)).toBe(UNFORMATTED);
    expect(tools.calls).toEqual([]);
  });

  it('stops a dry run without writing', async () => {
    const created = repository();

    await expect(fix(created.root, endingBuild({ status: 130 }), { dryRun: true })).rejects.toThrow(
      'was interrupted (exit status 130)',
    );

    expect(read(created, FILE)).toBe(UNFORMATTED);
  });

  it('puts back what it wrote before a later tool was interrupted and could be verified', async () => {
    const created = repository();
    const tools = fakeJvmTools({
      failure: { 'java-format-fix': { status: 130, stdout: '', stderr: '' } },
    });
    const analyzeFixes = () => Promise.resolve({ findings: [] });
    const recipes = [
      {
        id: 'rename',
        presets: ['java'],
        scope: 'file',
        safety: 'safe',
        rules: [{ tool: 'pmd', rule: 'UnusedImports' }],
        plan: () => ({
          fixes: [
            {
              finding: { tool: 'pmd', rule: 'UnusedImports', path: FILE, line: 1 },
              edits: [{ type: 'write', path: FILE, text: 'package demo;\nclass  B {}\n' }],
            },
          ],
        }),
      },
    ];

    const run = fix(created.root, tools, { recipes, analyzeFixes });

    await expect(run).rejects.toThrow('java-format-fix was interrupted');
    expect(tools.calls.map(({ operation }) => operation)).toContain('java-format-fix');
    expect(read(created, FILE)).toBe(UNFORMATTED);
  });

  it('goes on after a tool that timed out', async () => {
    const created = repository();
    const tools = endingBuild({ status: null, signal: 'SIGTERM', error: new Error('ETIMEDOUT') });

    const result = await fix(created.root, tools);

    expect(result.fixedFiles).toEqual([FILE]);
    expect(result.toolErrors).toHaveLength(1);
  });
});

const ENGINE_OFF =
  'nitpicker: the engine did not check the Java format, google-java-format does: ' +
  'the engine is off (NITPICKER_ENGINE=off)\n';
const STOPPED = `${ENGINE_OFF}nitpicker: --fix was stopped before it finished; `;
const EDITED = {
  'fix-tools': 'package demo;\nclass B {}\n// mine\n',
  'java-format-fix': 'package demo;\nclass  B {}\n// mine\n',
};

const SIGNALLED_FIX = path.join(import.meta.dirname, 'test-support/signalled-fix.mts');

describe.skipIf(process.platform === 'win32')('--fix when nitpicker itself is signalled', () => {
  it.each(['java-format-fix', 'verification'])(
    'puts the written files back when the signal arrives during %s',
    (moment) => {
      const created = repository();

      const result = spawnSync(
        process.execPath,
        [SIGNALLED_FIX, created.root, fixCache(), moment],
        { encoding: 'utf8', timeout: 10_000 },
      );

      expect(result.status).toBe(130);
      expect(result.stdout).toBe('');
      expect(result.stderr).toBe(`${STOPPED}the files it had changed were put back\n`);
      expect(read(created, FILE)).toBe(UNFORMATTED);
    },
  );

  it.each(['fix-tools', 'java-format-fix'] as const)(
    'keeps an edit made during the run, before the signal at %s',
    (moment) => {
      const created = repository();

      const result = spawnSync(
        process.execPath,
        [SIGNALLED_FIX, created.root, fixCache(), moment, '// mine\n'],
        { encoding: 'utf8', timeout: 10_000 },
      );

      expect(result.status).toBe(130);
      expect(result.stderr).toBe(
        `${STOPPED}could not restore ${path.join(created.root, FILE)}: ` +
          'changed while --fix ran, left as is\n',
      );
      expect(read(created, FILE)).toBe(EDITED[moment]);
    },
  );
});
