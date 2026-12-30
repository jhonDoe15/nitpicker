import { afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { FRESH_MODULES_VARIABLE } from '../../../../../shared/processes/run-hosts/fresh-modules.mts';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { fieldsOf, parseJson } from '../../../../../shared/values/readers.mts';
import { hostedRun } from '../oxlint-plan.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import type { listNativeRules } from './rule-listing.mts';

const root = scratchTrees('nitpicker-oxlint-plan-')({});
const hasEngine = findEngine(process.env) !== undefined;

type Written = { readonly stdout: string[]; readonly stderr: string[] };

function native(rules: readonly string[]): typeof listNativeRules {
  return () => Promise.resolve([...rules]);
}

function sinks(nativeRules = native([])): {
  written: Written;
  output: Parameters<typeof hostedRun>[1];
} {
  const written: Written = { stdout: [], stderr: [] };
  return {
    written,
    output: {
      nativeRules,
      stdout: { write: (text) => written.stdout.push(text) },
      stderr: { write: (text) => written.stderr.push(text) },
    },
  };
}

describe('planning as a program', () => {
  const originalExitCode = process.exitCode;
  const originalArguments = process.argv;

  afterEach(() => {
    process.exitCode = originalExitCode;
    process.argv = originalArguments;
    Reflect.deleteProperty(process.env, FRESH_MODULES_VARIABLE);
  });

  it.skipIf(!hasEngine)('prints the plan with the native rules and exits with zero', async () => {
    const { written, output } = sinks(native(['no-debugger']));

    await expect(hostedRun([root, 'missing/*.ts'], output)).resolves.toBe(0);

    expect(written.stderr).toEqual([]);
    expect(parseJson(written.stdout.join(''))).toEqual({
      endToEndRoot: 'e2e',
      groups: [],
      noInlineConfig: [],
      typedPluginRules: [],
      ruleMessages: {},
      nativeRules: ['no-debugger'],
    });
    expect(process.env[FRESH_MODULES_VARIABLE]).toMatch(/^[\da-f-]{36}$/u);
  });

  it.skipIf(!hasEngine)(
    'leaves the end-to-end root out of the plan when the layout has no end-to-end tests',
    async () => {
      const layout = readLayout();
      const { written, output } = sinks();

      await hostedRun([root, 'missing/*.ts'], {
        ...output,
        layout: () => ({ ...layout, isEndToEndTest: () => false }),
      });

      expect(Object.keys(fieldsOf(parseJson(written.stdout.join(''))))).toEqual([
        'groups',
        'noInlineConfig',
        'typedPluginRules',
        'ruleMessages',
        'nativeRules',
      ]);
    },
  );

  it.each([
    ['an error', new Error('policy did not load'), 'policy did not load'],
    ['a value that is not an error', 'plain text', 'plain text'],
    [
      'an error without a stack',
      Object.assign(new Error('no stack'), { stack: undefined }),
      'no stack',
    ],
  ])('reports %s that fails the planning', async (_, failure, text) => {
    const { written, output } = sinks(vi.fn().mockRejectedValue(failure));

    await expect(hostedRun([root, 'missing/*.ts'], output)).resolves.toBe(2);

    expect(written).toEqual({ stdout: [], stderr: [`oxlint planning failed: ${text}\n`] });
  });
});

describe('planning without the engine', () => {
  it('fails, since the engine works out the plan', async () => {
    vi.stubEnv('NITPICKER_ENGINE', 'off');
    const { written, output } = sinks();
    try {
      await expect(hostedRun([root, '*.ts'], output)).resolves.toBe(2);
    } finally {
      vi.unstubAllEnvs();
    }

    expect(written.stderr).toEqual([
      'oxlint planning failed: nitpicker-engine is not available for this platform\n',
    ]);
  });
});
