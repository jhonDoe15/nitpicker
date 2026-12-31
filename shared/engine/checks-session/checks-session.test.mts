import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { findEngine } from '../engine-binary.mts';
import { runEngineSync } from '../engine-run.mts';
import { type ChecksSession, startChecksSession } from './checks-session.mts';
import { sharedOrOwnRun } from './client.mts';
import { BINARY_FILE, CHECKS_SESSION_VARIABLE } from './protocol.mts';

const binary = findEngine(process.env) ?? '';
const projectWith = useTempProjects('nitpicker-checks-session-test-');
const SOURCE = 'export const merged = (given: object) => ({ name: "a", ...given, name: "b" });\n';
const sessions: ChecksSession[] = [];

afterEach(() => {
  for (const session of sessions.splice(0)) {
    session.close();
  }
});

function started(): NodeJS.ProcessEnv {
  const session = startChecksSession({ ...process.env }, { fix: false });
  sessions.push(session);
  return { ...process.env, ...session.environment };
}

type Asked = { readonly call: string[]; readonly out: string; readonly answer: string };

function asked(command: string): Asked {
  const root = projectWith({ 'src/a.ts': SOURCE, files: 'src/a.ts\n' });
  const answer = path.join(root, 'answer.json');
  const step = [command, '--project', root, '--files', path.join(root, 'files'), '--out', answer];
  const steps = path.join(root, 'steps');
  const out = path.join(root, 'ended');
  writeFileSync(steps, `${JSON.stringify(step)}\n`);
  return { call: ['project-checks', '--steps', steps, '--out', out], out, answer };
}

function ownAnswer(): string {
  const { call, answer } = asked('overwritten-merge');
  runEngineSync(call, { binary });
  return readFileSync(answer, 'utf8');
}

describe.skipIf(binary === '')('a project-checks call of a monorepo run', () => {
  it('is answered by the session as an engine of its own would', () => {
    const own = asked('overwritten-merge');
    runEngineSync(own.call, { binary });
    const shared = asked('overwritten-merge');
    const environment = started();
    expect(sharedOrOwnRun(shared.call, { binary, environment }).status).toBe(0);
    expect(readFileSync(shared.answer, 'utf8')).toBe(readFileSync(own.answer, 'utf8'));
    expect(readFileSync(shared.out, 'utf8')).toBe(readFileSync(own.out, 'utf8'));
  });

  it('runs in a process of its own when the session does not serve its command', () => {
    const { call, out } = asked('token-copies');
    sharedOrOwnRun(call, { binary, environment: started() });
    expect(readFileSync(out, 'utf8')).not.toBe('');
  });

  it('runs in a process of its own after its session ended', () => {
    const ended = projectWith({ [BINARY_FILE]: binary, seen: '' });
    const { call, answer } = asked('overwritten-merge');
    const environment = { [CHECKS_SESSION_VARIABLE]: ended };
    expect(sharedOrOwnRun(call, { binary, environment }).status).toBe(0);
    expect(readFileSync(answer, 'utf8')).toBe(ownAnswer());
  });

  it('runs in a process of its own when the session was started from another engine', () => {
    const other = projectWith({ [BINARY_FILE]: '/another/engine', seen: '' });
    const { call, answer } = asked('overwritten-merge');
    const environment = { [CHECKS_SESSION_VARIABLE]: other };
    expect(sharedOrOwnRun(call, { binary, environment }).status).toBe(0);
    expect(readFileSync(answer, 'utf8')).toBe(ownAnswer());
  });

  it('runs in a process of its own without a session that serves', () => {
    const missing = path.join(projectWith({ 'a.txt': '' }), 'missing');
    const { call, answer } = asked('overwritten-merge');
    const environment = { [CHECKS_SESSION_VARIABLE]: missing };
    expect(sharedOrOwnRun(call, { binary, environment }).status).toBe(0);
    expect(readFileSync(answer, 'utf8')).toBe(ownAnswer());
  });
});

describe('a run without a session', () => {
  it('is what a fix run, a missing engine or sessions turned off get', () => {
    const off = { ...process.env, NITPICKER_NO_ENGINE_SESSIONS: '1' };
    expect(startChecksSession({ NITPICKER_ENGINE: 'off' }, { fix: false }).environment).toEqual({});
    expect(startChecksSession(off, { fix: false }).environment).toEqual({});
    const unstartable = path.join(projectWith({ engine: 'not a program' }), 'engine');
    const broken = { ...process.env, NITPICKER_ENGINE: unstartable };
    expect(startChecksSession(broken, { fix: false }).environment).toEqual({});
    expect(startChecksSession({ ...process.env }, { fix: true }).environment).toEqual({});
  });
});
