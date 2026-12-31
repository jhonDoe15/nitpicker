import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { findEngine } from '../engine-binary.mts';
import {
  answeredBySession,
  CHECKS_SESSION_VARIABLE,
  type ChecksSession,
  startChecksSession,
} from './checks-session.mts';

const binary = findEngine(process.env);
const projectWith = useTempProjects('nitpicker-checks-session-test-');
const SOURCE = 'export const total = (rows: number[]) => rows.map((row) => row || 1);\n';
const sessions: ChecksSession[] = [];

afterEach(() => {
  for (const session of sessions.splice(0)) {
    session.close();
  }
});

function started(): NodeJS.ProcessEnv {
  const session = startChecksSession({ ...process.env });
  sessions.push(session);
  return { ...process.env, ...session.environment };
}

function callFor(command: string): { steps: string; out: string; answer: string } {
  const root = projectWith({ 'src/a.ts': SOURCE, files: 'src/a.ts\n' });
  const answer = path.join(root, 'answer.json');
  const step = [command, '--project', root, '--files', path.join(root, 'files'), '--out', answer];
  const steps = path.join(root, 'steps');
  writeFileSync(steps, `${JSON.stringify(step)}\n`);
  return { steps, out: path.join(root, 'ended'), answer };
}

describe.skipIf(binary === undefined)('the session of a monorepo run', () => {
  it('answers a project-checks call as the engine of its own would', () => {
    const { steps, out, answer } = callFor('overwritten-merge');
    const ended = answeredBySession(started(), binary ?? '', { steps, out });
    expect(ended).toEqual({ status: 0, stdout: '', stderr: '' });
    expect(readFileSync(out, 'utf8')).toBe('null\n');
    expect(readFileSync(answer, 'utf8')).toContain('"findings"');
  });

  it('leaves a command it does not serve to a process of its own', () => {
    const { steps, out } = callFor('token-copies');
    expect(answeredBySession(started(), binary ?? '', { steps, out })).toBeUndefined();
  });

  it('is not asked by a caller with another engine', () => {
    const { steps, out } = callFor('overwritten-merge');
    expect(answeredBySession(started(), process.execPath, { steps, out })).toBeUndefined();
  });
});

describe('a call without a session', () => {
  it('is left to a process of its own', () => {
    const folder = path.join(projectWith({ 'a.txt': '' }), 'missing');
    const files = { steps: 'steps', out: 'out' };
    expect(answeredBySession({}, 'engine', files)).toBeUndefined();
    expect(answeredBySession({ [CHECKS_SESSION_VARIABLE]: folder }, 'engine', files)).toBeUndefined();
  });

  it('is what a run without an engine or with sessions off gets', () => {
    expect(startChecksSession({ NITPICKER_ENGINE: 'off' }).environment).toEqual({});
    expect(
      startChecksSession({ ...process.env, NITPICKER_NO_ENGINE_SESSIONS: '1' }).environment,
    ).toEqual({});
  });
});
