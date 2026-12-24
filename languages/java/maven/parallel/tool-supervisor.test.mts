import { describe, expect, it } from 'vitest';
import { superviseTools } from './tool-supervisor.mts';

const TOOLS =
  'data:text/javascript,' +
  encodeURIComponent(
    [
      'export function pass() {}',
      "export function fail(options) { throw new Error(options.reason); }",
      "export function crash(options) { process.stderr.write(options.text); process.exit(3); }",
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
