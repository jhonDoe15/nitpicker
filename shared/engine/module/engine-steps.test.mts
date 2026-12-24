import { afterEach, describe, expect, it, vi } from 'vitest';
import type { EngineHandle, EngineLaunch, EngineRun } from '../engine-run.mts';
import { runSteps, runStepsTogether, type EngineStep, type EngineSteps } from './engine-steps.mts';
import { SESSIONS_VARIABLE } from './session/session-launch.mts';

const DONE: EngineRun = { status: 0, stdout: '', stderr: '' };

function step(name: string, timeoutMs?: number): EngineStep {
  return { argumentList: [name], binary: '/engine', environment: {}, timeoutMs };
}

function* family(names: readonly string[], seen: string[]): EngineSteps<string> {
  const answers: string[] = [];
  for (const name of names) {
    const ran = yield step(name);
    answers.push(`${name}:${String(ran.status)}`);
  }
  seen.push(`done ${names.join('+')}`);
  return answers.join(',');
}

function recording(events: string[]): EngineLaunch {
  return (argumentList) => {
    const [name = ''] = argumentList;
    events.push(`start ${name}`);
    return () => {
      events.push(`wait ${name}`);
      return { ...DONE, status: name.length };
    };
  };
}

describe('runSteps', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('runs a call with a deadline in a process of its own when the build has no sessions', () => {
    vi.stubEnv(SESSIONS_VARIABLE, '');
    function* timed(): EngineSteps<EngineRun> {
      return yield {
        argumentList: ['--print', '1 + 1'],
        binary: process.execPath,
        environment: {},
        timeoutMs: 60_000,
      };
    }

    expect(runSteps(timed())).toStrictEqual({ status: 0, stdout: '2\n', stderr: '' });
  });

  it('resumes the family with each result in turn', () => {
    const seen: string[] = [];
    const ran: string[] = [];

    const value = runSteps(family(['a', 'bb'], seen), (argumentList) => {
      ran.push(argumentList.join(' '));
      return { ...DONE, status: ran.length };
    });

    expect(value).toBe('a:1,bb:2');
    expect(ran).toStrictEqual(['a', 'bb']);
  });

  it('throws a failed call inside the family, where its cleanup runs', () => {
    const cleaned: string[] = [];
    function* withCleanup(): EngineSteps<void> {
      try {
        yield step('a');
      } finally {
        cleaned.push('a');
      }
    }

    expect(() => {
      runSteps(withCleanup(), () => {
        throw new Error('spawn failed');
      });
    }).toThrow('spawn failed');
    expect(cleaned).toStrictEqual(['a']);
  });

  it('throws when a family yields no call before it ends', () => {
    const broken = Object.assign(family(['a'], []), {
      next: () => ({ done: false, value: undefined }),
    });

    expect(() => runSteps(broken, () => DONE)).toThrow(
      'The engine steps stopped before they finished',
    );
  });
});

describe('runStepsTogether', () => {
  it('starts every family call of a round before the first wait', () => {
    const events: string[] = [];
    const seen: string[] = [];

    const outcomes = runStepsTogether(
      [family(['a', 'bb'], seen), family(['ccc'], seen), family([], seen)],
      { launch: recording(events) },
    );

    expect(outcomes).toStrictEqual([
      { ok: true, value: 'a:1,bb:2' },
      { ok: true, value: 'ccc:3' },
      { ok: true, value: '' },
    ]);
    expect(events).toStrictEqual([
      'start a',
      'start ccc',
      'wait a',
      'wait ccc',
      'start bb',
      'wait bb',
    ]);
  });

  it('keeps the others going when one family fails, and gives each failure in its place', () => {
    const seen: string[] = [];
    function* failing(): EngineSteps<void> {
      yield step('x');
      throw new Error('bad report');
    }

    const outcomes = runStepsTogether([failing(), family(['a'], seen)], {
      launch: recording([]),
    });

    expect(outcomes[0]).toStrictEqual({ ok: false, error: new Error('bad report') });
    expect(outcomes[1]).toStrictEqual({ ok: true, value: 'a:1' });
  });

  it('runs a call with a deadline of its own as its own engine process by default', () => {
    function* timed(): EngineSteps<number | undefined> {
      const ran = yield {
        argumentList: ['-e', 'process.exit(3)'],
        binary: process.execPath,
        environment: { ...process.env },
        timeoutMs: 60_000,
      };
      return ran.status;
    }

    const outcomes = runStepsTogether([timed()], { launch: recording([]) });

    expect(outcomes).toStrictEqual([{ ok: true, value: 3 }]);
  });

  it('starts a call with a deadline of its own beside the shared launch', () => {
    const events: string[] = [];
    const deadlines: (number | undefined)[] = [];
    const start = (called: EngineStep): EngineHandle => {
      deadlines.push(called.timeoutMs);
      return () => DONE;
    };
    function* timed(): EngineSteps<number | undefined> {
      return (yield step('t', 900)).status;
    }

    const outcomes = runStepsTogether([timed(), family(['a'], [])], {
      launch: recording(events),
      start,
    });

    expect(deadlines).toStrictEqual([900]);
    expect(events).toStrictEqual(['start a', 'wait a']);
    expect(outcomes[0]).toStrictEqual({ ok: true, value: 0 });
  });

  it('throws a wait that fails inside its own family only', () => {
    const failingLaunch: EngineLaunch = (argumentList) => () => {
      if (argumentList[0] === 'x') {
        throw new Error('lost');
      }
      return DONE;
    };
    function* caught(): EngineSteps<string> {
      try {
        yield step('x');
        return 'ran';
      } catch {
        return 'caught';
      }
    }

    expect(
      runStepsTogether([caught(), family(['a'], [])], { launch: failingLaunch }),
    ).toStrictEqual([
      { ok: true, value: 'caught' },
      { ok: true, value: 'a:0' },
    ]);
  });

  it('throws a call that cannot start inside its own family, and still runs the others', () => {
    const cleaned: string[] = [];
    function* withCleanup(): EngineSteps<void> {
      try {
        yield step('x');
      } finally {
        cleaned.push('x');
      }
    }
    const launch: EngineLaunch = (argumentList) => {
      if (argumentList[0] === 'x') {
        throw new Error('no temporary folder');
      }
      return () => DONE;
    };

    const outcomes = runStepsTogether([withCleanup(), family(['a'], [])], { launch });

    expect(outcomes[0]).toStrictEqual({ ok: false, error: new Error('no temporary folder') });
    expect(outcomes[1]).toStrictEqual({ ok: true, value: 'a:0' });
    expect(cleaned).toStrictEqual(['x']);
  });
});
