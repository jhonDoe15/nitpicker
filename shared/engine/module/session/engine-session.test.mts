import { chmodSync, existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../test-support/temp-projects.mts';
import { drawnItems } from '../../../traversal.mts';
import {
  finishSessions,
  sessionFor,
  sessionInbox,
  sessionProcess,
  sessionsOf,
  withEngineSessions,
  withSessionEnvironment,
  withSessionRoot,
  type SessionCall,
} from './engine-session.mts';
import { SESSIONS_VARIABLE } from './sessions-root.config.mts';

const projectWith = useTempProjects('nitpicker-engine-session-');
const CALL: SessionCall = {
  binary: '/engine',
  environment: { A: '1' },
  settings: [['--jdk', '/jdk']],
};
const POLL_MS = 10;
const POLL_LIMIT = 1000;

afterEach(() => {
  vi.unstubAllEnvs();
});

function pollUntil(isDone: () => boolean): void {
  let polls = 0;
  function nextPause(): number | undefined {
    polls += 1;
    return isDone() || polls > POLL_LIMIT ? undefined : POLL_MS;
  }
  for (const pause of drawnItems(nextPause)) {
    Atomics.wait(new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT)), 0, 0, pause);
  }
}

function saidBySession(root: string, statsDirectory: string | undefined, inbox: string): string {
  const said = path.join(root, 'said.txt');
  const binary = path.join(root, 'engine.sh');
  const script = `#!/bin/sh\necho "$@" > "${said}.part" && mv "${said}.part" "${said}"\n`;
  writeFileSync(binary, script);
  chmodSync(binary, 0o755);
  const environment = { PATH: process.env['PATH'] };
  sessionProcess(statsDirectory)(inbox, { ...CALL, binary, environment });
  pollUntil(() => existsSync(said));
  return readFileSync(said, 'utf8').trim();
}

describe('sessionFor', () => {
  it('starts one session when two callers race on one key', () => {
    const root = projectWith({});
    const started: string[] = [];
    const start = (inbox: string): void => {
      started.push(inbox);
    };

    const first = sessionFor(root, 'key', start);
    const second = sessionFor(root, 'key', start);

    expect(second).toBe(first);
    expect(started).toStrictEqual([first]);
    expect(path.dirname(first ?? '')).toBe(root);
  });

  it('gives each key its own inbox', () => {
    const root = projectWith({});
    const started: string[] = [];

    const one = sessionFor(root, 'one', (inbox) => started.push(inbox));
    const other = sessionFor(root, 'other', (inbox) => started.push(inbox));

    expect(one).not.toBe(other);
    expect(started).toStrictEqual([one, other]);
  });

  it('gives no inbox and starts nothing once the folder is gone', () => {
    const root = projectWith({});
    rmSync(root, { recursive: true, force: true });
    const started: string[] = [];

    expect(sessionFor(root, 'key', (inbox) => started.push(inbox))).toBeUndefined();
    expect(started).toStrictEqual([]);
  });

  it('keeps the inbox when the session cannot start', () => {
    const root = projectWith({});

    const inbox = sessionFor(root, 'key', () => {
      throw new Error('cannot start');
    });

    expect(path.dirname(inbox ?? '')).toBe(root);
    expect(existsSync(inbox ?? '')).toBe(true);
  });
});

describe('sessionInbox', () => {
  it('hands the session its call and gives other settings another inbox', () => {
    const root = projectWith({});
    const calls: SessionCall[] = [];
    const sessions = { root, start: (_inbox: string, call: SessionCall) => calls.push(call) };
    const other = { ...CALL, settings: [['--synthetic-parameter-names', undefined]] as const };

    const first = sessionInbox(sessions, CALL);
    const again = sessionInbox(sessions, CALL);
    const second = sessionInbox(sessions, other);

    expect(again).toBe(first);
    expect(second).not.toBe(first);
    expect(calls).toStrictEqual([CALL, other]);
  });
});

describe('sessionsOf', () => {
  it('names the sessions folder only when the environment gives one that is not off', () => {
    expect(sessionsOf({ [SESSIONS_VARIABLE]: '/sessions' })?.root).toBe('/sessions');
    expect(sessionsOf({ [SESSIONS_VARIABLE]: 'off' })).toBeUndefined();
    expect(sessionsOf({ [SESSIONS_VARIABLE]: '' })).toBeUndefined();
    expect(sessionsOf({})).toBeUndefined();
  });
});

describe.skipIf(process.platform === 'win32')('sessionProcess', () => {
  it('starts the session with the shared settings, its inbox and its counters file', () => {
    const root = projectWith({ 'stats/.keep': '' });
    const inbox = path.join(root, 'inbox');

    const said = saidBySession(root, path.join(root, 'stats'), inbox);

    const stats = path.join(root, 'stats', 'inbox.jsonl');
    expect(said).toBe(`--jdk /jdk --debug build-stats=${stats} session --inbox ${inbox}`);
  });

  it.each([undefined, ''])('starts without counters when the stats folder is %j', (stats) => {
    const root = projectWith({});
    const inbox = path.join(root, 'inbox');

    expect(saidBySession(root, stats, inbox)).toBe(`--jdk /jdk session --inbox ${inbox}`);
  });
});

describe('finishSessions', () => {
  it('tells every session to finish and waits until each has gone', () => {
    const root = projectWith({ 'a/session.json': '{}', 'b/alive': '1' });
    const pauses: number[] = [];

    finishSessions(root, {
      pause: (milliseconds) => {
        pauses.push(milliseconds);
        if (existsSync(path.join(root, 'a', 'finish'))) {
          rmSync(path.join(root, 'a', 'session.json'));
        }
      },
    });

    expect(existsSync(path.join(root, 'a', 'finish'))).toBe(true);
    expect(existsSync(path.join(root, 'b', 'finish'))).toBe(true);
    expect(pauses).toHaveLength(1);
  });

  it('stops waiting at the deadline', () => {
    const root = projectWith({ 'a/session.json': '{}' });
    const pauses: number[] = [];

    finishSessions(root, { waitMs: 0, pause: (milliseconds) => pauses.push(milliseconds) });

    expect(pauses).toStrictEqual([]);
  });
});

describe('withEngineSessions', () => {
  it('names a fresh folder to the build and removes it afterwards', () => {
    vi.stubEnv(SESSIONS_VARIABLE, undefined);
    const parent = projectWith({});
    let named: string | undefined;

    const root = withEngineSessions(parent, (given) => {
      named = process.env[SESSIONS_VARIABLE];
      return given;
    });

    expect(named).toBe(root);
    expect(path.dirname(root ?? '')).toBe(parent);
    expect(existsSync(root ?? '')).toBe(false);
    expect(process.env[SESSIONS_VARIABLE]).toBeUndefined();
  });

  it('runs without sessions when they are off', () => {
    vi.stubEnv(SESSIONS_VARIABLE, 'off');

    expect(withEngineSessions(projectWith({}), (given) => given)).toBeUndefined();
    expect(process.env[SESSIONS_VARIABLE]).toBe('off');
  });
});

describe('withSessionRoot', () => {
  it('adds the sessions folder to an environment the build tool gets', () => {
    expect(withSessionRoot({ A: '1' }, '/sessions')).toStrictEqual({
      A: '1',
      [SESSIONS_VARIABLE]: '/sessions',
    });
    expect(withSessionRoot({ A: '1' }, undefined)).toStrictEqual({ A: '1' });
    expect(withSessionRoot(undefined, '/sessions')).toBeUndefined();
  });
});

describe('withSessionEnvironment', () => {
  it('hands the body its holder with the sessions folder added to the environment', () => {
    vi.stubEnv(SESSIONS_VARIABLE, undefined);
    const holder = { tool: 'mvn', environment: { A: '1' } };
    const parent = projectWith({});
    let named: string | undefined;

    const given = withSessionEnvironment(holder, parent, (sessionHolder) => {
      named = process.env[SESSIONS_VARIABLE];
      return sessionHolder;
    });

    expect(given).toStrictEqual({
      tool: 'mvn',
      environment: { A: '1', [SESSIONS_VARIABLE]: named },
    });
  });
});
