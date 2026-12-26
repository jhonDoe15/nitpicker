import { describe, expect, it } from 'vitest';
import { createGoContext } from '../go-steps.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { run } from './go-process.mts';

type Result = { status: number | null; stdout?: string; stderr?: string; error?: Error };

function contextWith(environment: Environment, result: Result) {
  const calls: { program: string; args: readonly string[]; timeout: unknown }[] = [];
  const spawn = (program: string, args: readonly string[], options: { timeout?: unknown }) => {
    calls.push({ program, args, timeout: options.timeout });
    return result;
  };
  return {
    calls,
    context: createGoContext({
      projectRoot: '/project',
      settings: {},
      policy: {},
      reportRoot: '/report',
      spawn,
      environment,
    }),
  };
}

describe('Go tool deadlines', () => {
  it('gives each Go command 25 minutes when no analyzer timeout is configured', () => {
    const { calls, context } = contextWith({}, { status: 0, stdout: '', stderr: '' });
    run(context, ['go', 'version'], { rule: 'go-missing' });
    expect(calls[0]?.timeout).toBe(25 * 60_000);
  });

  it('gives each Go command the configured analyzer deadline and names it on a timeout', () => {
    const { calls, context } = contextWith(
      { NITPICKER_ANALYZER_TIMEOUT_MS: String(90 * 60_000) },
      { status: null, error: Object.assign(new Error('timed out'), { code: 'ETIMEDOUT' }) },
    );
    expect((): unknown => run(context, ['go', 'vet', './...'], { rule: 'go-vet-failed' })).toThrow(
      'go vet timed out after 90 minutes',
    );
    expect(calls[0]?.timeout).toBe(90 * 60_000);
  });
});

describe('what a failed Go command reports', () => {
  function messageOf(command: readonly string[], result: Result): string {
    const { context } = contextWith({}, result);
    try {
      run(context, command, { rule: 'failed' });
    } catch (error) {
      return error instanceof Error ? error.message : '';
    }
    return '';
  }

  it('keeps only the end of a long output', () => {
    const message = messageOf(['go', 'vet'], { status: 1, stdout: 'a'.repeat(5000), stderr: 'z' });
    expect(message.startsWith('go vet exited 1:\n...aaa')).toBe(true);
    expect(message.endsWith('a\nz')).toBe(true);
    expect(message.length).toBe('go vet exited 1:\n...'.length + 3000);
  });

  it('says there was no output when the command wrote none', () => {
    expect(messageOf(['go', 'vet'], { status: 2 })).toBe('go vet exited 2:\nno diagnostic output');
  });

  it.each([
    ['ENOENT', 'golangci-lint was not found'],
    ['EACCES', 'golangci-lint run could not run: denied'],
  ])('explains a %s start failure of another program', (code, expected) => {
    const error = Object.assign(new Error('denied'), { code });
    expect(messageOf(['golangci-lint', 'run'], { status: null, error })).toBe(expected);
  });
});

describe("the engine's log", () => {
  it('is not passed to a Go tool, which runs the code of the project', () => {
    const passed: unknown[] = [];
    const context = createGoContext({
      projectRoot: '/project',
      settings: {},
      policy: {},
      reportRoot: '/report',
      spawn: (
        _program: string,
        _args: unknown,
        options: { env?: Readonly<Record<string, unknown>> | undefined },
      ) => {
        passed.push(options.env?.['NITPICKER_ENGINE_CRASHES']);
        return { status: 0, stdout: '', stderr: '' };
      },
      environment: { NITPICKER_ENGINE_CRASHES: '/log' },
    });

    run(context, ['go', 'test'], { rule: 'go-test-failed' });

    expect(passed).toEqual([undefined]);
  });
});
