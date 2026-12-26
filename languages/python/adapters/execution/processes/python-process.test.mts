import type { SpawnOptions } from 'node:child_process';
import { describe, expect, it } from 'vitest';
import { probe, run } from './python-process.mts';
import type { ProcessContext, SpawnResult } from '../typed/process-types.mts';

function contextOf(result: Partial<SpawnResult>): ProcessContext {
  return {
    projectRoot: '/project',
    env: {},
    launcher: { description: 'test', launch: (tool, args) => ({ command: tool, args, env: {} }) },
    spawn: () => ({
      status: 0,
      signal: undefined,
      stdout: '',
      stderr: '',
      error: undefined,
      ...result,
    }),
  };
}

describe('running a tool', () => {
  it('says why a tool could not run', () => {
    const context = contextOf({
      error: Object.assign(new Error('permission denied'), { code: 'EACCES' }),
    });

    expect(() => run(context, ['ruff', 'check'], { rule: 'ruff-failed' })).toThrow(
      'ruff check could not run in the test environment: permission denied',
    );
  });

  it('probes without a cache to keep the answer in', () => {
    expect(probe(contextOf({ stdout: '1.2\n' }), ['ruff', '--version']).stdout).toBe('1.2\n');
  });
});

describe("the engine's log", () => {
  it('is not passed to a Python tool, which runs the code of the project', () => {
    const passed: unknown[] = [];
    const context: ProcessContext = {
      ...contextOf({}),
      env: { NITPICKER_ENGINE_CRASHES: '/log' },
      spawn: (_command: string, _args: readonly string[], options: SpawnOptions) => {
        passed.push(options.env?.['NITPICKER_ENGINE_CRASHES']);
        return { status: 0, signal: undefined, stdout: '', stderr: '', error: undefined };
      },
    };

    run(context, ['pytest'], { rule: 'tests-failed' });

    expect(passed).toEqual([undefined]);
  });
});
