import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { findEngine } from '../engine-binary.mts';
import { NOT_FINISHED, runEngineSync } from '../engine-run.mts';
import { startChecksSession } from './checks-session.mts';
import { sharedOrOwnRun } from './client.mts';
import { BINARY_FILE, CHECKS_SESSION_VARIABLE, ready } from './protocol.mts';

const binary = findEngine(process.env) ?? '';
const projectWith = useTempProjects('nitpicker-checks-session-slow-test-');
const SOURCE = 'export const merged = (given: object) => ({ name: "a", ...given, name: "b" });\n';

function callIn(root: string): { call: string[]; answer: string } {
  const answer = path.join(root, 'answer.json');
  const files = path.join(root, 'files');
  const step = ['overwritten-merge', '--project', root, '--files', files, '--out', answer];
  const steps = path.join(root, 'steps');
  writeFileSync(steps, `${JSON.stringify(step)}\n`);
  const call = ['project-checks', '--steps', steps, '--out', path.join(root, 'ended')];
  return { call, answer };
}

function ownAnswer(): string {
  const { call, answer } = callIn(projectWith({ 'src/a.ts': SOURCE, files: 'src/a.ts\n' }));
  runEngineSync(call, { binary });
  return readFileSync(answer, 'utf8');
}

describe.skipIf(binary === '' || process.platform === 'win32')('a session that fails', () => {
  it('is stopped when a step never ends', () => {
    const root = projectWith({ 'src/a.ts': SOURCE, files: 'src/a.ts\n' });
    rmSync(path.join(root, 'src/a.ts'));
    execFileSync('mkfifo', [path.join(root, 'src/a.ts')], { timeout: 10_000 });
    const session = startChecksSession({ ...process.env }, { fix: false });
    const environment = { ...process.env, ...session.environment };
    const ended = sharedOrOwnRun(callIn(root).call, { binary, environment, timeoutMs: 500 });
    session.close();
    expect(ended.stderr).toBe(NOT_FINISHED);
    expect(existsSync(environment[CHECKS_SESSION_VARIABLE] ?? '')).toBe(false);
  });

  it('leaves the call to a process of its own when it dies with the request', () => {
    const root = projectWith({ 'src/a.ts': SOURCE, files: 'src/a.ts\n' });
    const pid = execFileSync('sh', ['-c', 'sleep 1 >/dev/null 2>&1 & echo $!'], {
      encoding: 'utf8',
      timeout: 10_000,
    }).trim();
    const folder = projectWith({
      [BINARY_FILE]: binary,
      'session.json': JSON.stringify({ pid: Number(pid) }),
    });
    const written = statSync(path.join(folder, BINARY_FILE)).mtimeMs;
    writeFileSync(path.join(folder, 'alive'), String(Math.round(written)));
    const { call, answer } = callIn(root);
    const environment = { [CHECKS_SESSION_VARIABLE]: folder };
    expect(sharedOrOwnRun(call, { binary, environment }).status).toBe(0);
    expect(readFileSync(answer, 'utf8')).toBe(ownAnswer());
  });

  it('is given up on when it never becomes ready', () => {
    const folder = projectWith({ [BINARY_FILE]: binary });
    expect(ready(folder)).toBe(false);
    expect(existsSync(path.join(folder, 'failed'))).toBe(true);
  });
});
