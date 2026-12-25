import { describe, expect, it } from 'vitest';
import { familyLine, replayRuns, ruleIdsOf } from './test-support/engine-replay.mts';

const calls: string[] = [];

function report(engine: string): Promise<string[]> {
  calls.push(engine);
  return Promise.resolve([`from ${engine}`]);
}

describe('engine replay runs', () => {
  it('runs the stub, the engine and the rules themselves when all are available', async () => {
    calls.length = 0;

    const runs = await replayRuns(report, {
      stub: 'stub.sh',
      engine: 'nitpicker-engine',
      shellStubs: true,
    });

    expect(runs).toEqual({
      stubbed: ['from stub.sh'],
      fromEngine: ['from nitpicker-engine'],
      fromRules: ['from off'],
    });
    expect(calls.toSorted((left, right) => left.localeCompare(right))).toEqual([
      'nitpicker-engine',
      'off',
      'stub.sh',
    ]);
  });

  it('leaves the stub run out where shell stubs cannot run', async () => {
    calls.length = 0;

    const runs = await replayRuns(report, { stub: 'stub.sh', engine: 'e', shellStubs: false });

    expect(runs.stubbed).toEqual([]);
    expect(calls).not.toContain('stub.sh');
  });

  it('leaves the engine pair out when no engine is installed', async () => {
    calls.length = 0;

    const runs = await replayRuns(report, {
      stub: 'stub.sh',
      engine: undefined,
      shellStubs: true,
    });

    expect(runs).toEqual({ stubbed: ['from stub.sh'], fromEngine: [], fromRules: [] });
    expect(calls).toEqual(['stub.sh']);
  });
});

describe('family report lines', () => {
  it('writes the line of a rule in a listed family and leaves out other rules', () => {
    const line = familyLine(['react-web-api/']);
    const message = {
      ruleId: 'react-web-api/no-leaked-timeout',
      message: 'leak',
      severity: 2,
      line: 2,
      column: 3,
      endLine: 2,
      endColumn: 9,
    };

    expect([line('a.tsx', message), line('a.tsx', { ...message, ruleId: 'react-x/refs' })]).toEqual(
      ['a.tsx | 2 | 3 | 2 | 9 | react-web-api/no-leaked-timeout | leak', undefined],
    );
  });
});

describe('rule ids of report lines', () => {
  it('lists each rule once, sorted', () => {
    const lines = [
      'a.tsx | 1 | 1 | 1 | 2 | react-x/refs | note',
      'a.tsx | 2 | 1 | 2 | 2 | react-dom/no-script-url | note',
      'b.tsx | 3 | 1 | 3 | 2 | react-x/refs | note',
    ];

    expect(ruleIdsOf(lines)).toEqual(['react-dom/no-script-url', 'react-x/refs']);
  });
});
