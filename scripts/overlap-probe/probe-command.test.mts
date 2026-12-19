import { describe, expect, it } from 'vitest';
import { type ProbeDrift, probeCommand } from './probe-command.mts';

const CHECK = ['node', 'gen-overlap-probe.mts', '--check'];
const FRESH: ProbeDrift = { added: [], removed: [], formatted: true, closedGaps: [] };

function recorded(drift: ProbeDrift) {
  const calls: string[] = [];
  const steps = {
    drift() {
      calls.push('drift');
      return drift;
    },
    regenerate() {
      calls.push('regenerate');
    },
    report(reported: ProbeDrift) {
      calls.push(`report ${String(reported === drift)}`);
    },
  };
  return { calls, steps };
}

describe('the overlap probe command', () => {
  it('rewrites the probe fixture without --check', () => {
    const { calls, steps } = recorded(FRESH);

    expect([probeCommand(['node', 'gen-overlap-probe.mts'], steps), calls]).toEqual([
      0,
      ['regenerate'],
    ]);
  });

  it('passes a check whose fixture is current', () => {
    const { calls, steps } = recorded(FRESH);

    expect([probeCommand(CHECK, steps), calls]).toEqual([0, ['drift']]);
  });

  it('reports a fixture that is not formatted as printed', () => {
    const { calls, steps } = recorded({ ...FRESH, removed: ['old'], formatted: false });

    expect([probeCommand(CHECK, steps), calls]).toEqual([1, ['drift', 'report true']]);
  });

  it('reports an engine gap the engine closed', () => {
    const { calls, steps } = recorded({ ...FRESH, closedGaps: ['gap'] });

    expect([probeCommand(CHECK, steps), calls]).toEqual([1, ['drift', 'report true']]);
  });
});
