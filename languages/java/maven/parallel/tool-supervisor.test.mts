import { Readable } from 'node:stream';
import { describe, expect, it, vi } from 'vitest';
import { serveSupervisor, superviseTools } from './tool-supervisor.mts';

const TOOLS =
  'data:text/javascript,' +
  encodeURIComponent(
    [
      'export function pass() {}',
      'export function fail(options) { throw new Error(options.reason); }',
      'export function crash(options) { process.stderr.write(options.text); process.exit(3); }',
    ].join('\n'),
  );

const task = (name: string, options: unknown = {}) => ({ url: TOOLS, name, options });

describe('superviseTools', () => {
  it('gives each tool its own outcome: success, the error it threw, its stderr or its exit code', async () => {
    const outcomes = await superviseTools({
      limit: 2,
      tasks: [
        task('pass'),
        task('fail', { reason: 'no ruleset' }),
        task('crash', { text: ' out of memory \n' }),
        task('crash', { text: '' }),
      ],
    });

    expect(outcomes).toEqual([
      {},
      { error: { message: 'no ruleset' } },
      { error: { message: 'out of memory' } },
      { error: { message: 'exit code 3' } },
    ]);
  });
});

async function served(
  args: readonly string[],
  request: unknown,
): Promise<{ readonly output: string; readonly failures: number }> {
  const written: string[] = [];
  const fail = vi.fn<() => void>();
  await serveSupervisor(args, {
    stdin: Readable.from([Buffer.from(JSON.stringify(request))]),
    stdout: { write: (text: string) => written.push(text) },
    fail,
  });
  return { output: written.join(''), failures: fail.mock.calls.length };
}

describe('serveSupervisor', () => {
  it('runs the one tool it is asked for and reports what it threw', async () => {
    expect(await served(['one-tool'], task('pass'))).toEqual({ output: '', failures: 0 });
    expect(await served(['one-tool'], task('fail', { reason: 'no ruleset' }))).toEqual({
      output: '{"message":"no ruleset"}',
      failures: 1,
    });
    expect(await served(['one-tool'], task('missing'))).toEqual({
      output: JSON.stringify({ message: `${TOOLS} has no tool missing` }),
      failures: 1,
    });
  });

  it('supervises a list of tools and writes their outcomes', async () => {
    const { output } = await served([], { tasks: [task('pass')], limit: 1 });

    expect(output).toBe('[{}]');
  });
});
