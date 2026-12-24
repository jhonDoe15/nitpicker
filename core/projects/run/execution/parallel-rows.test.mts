import { describe, expect, it } from 'vitest';
import { captureOutput } from '../../../diff/reporting/test-support/output-capture.mts';
import { colorEnvironment } from './parallel-rows.mts';

function environmentOf(environment: NodeJS.ProcessEnv, terminal?: boolean): NodeJS.ProcessEnv {
  const { stdout } = captureOutput();
  return colorEnvironment({
    environment,
    stdout: terminal === undefined ? stdout : Object.assign(stdout, { isTTY: terminal }),
  });
}

describe('the colors of projects run at once', () => {
  it('forces colors into the piped output of a run shown on a terminal', () => {
    expect(environmentOf({ PATH: 'p' }, true)).toStrictEqual({ PATH: 'p', FORCE_COLOR: '1' });
  });

  it('keeps what the user decided about colors', () => {
    expect([
      environmentOf({ NO_COLOR: '1' }, true),
      environmentOf({ FORCE_COLOR: '0' }, true),
    ]).toStrictEqual([{ NO_COLOR: '1' }, { FORCE_COLOR: '0' }]);
  });

  it('adds nothing when the output is no terminal', () => {
    expect([environmentOf({}), environmentOf({ NO_COLOR: '' }, false)]).toStrictEqual([
      {},
      { NO_COLOR: '' },
    ]);
  });
});
