import { createHash } from 'node:crypto';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../test-support/temp-projects.mts';
import type { EngineLaunch } from '../../engine-run.mts';
import { openBuildSessions, stopSessions } from './build-sessions.mts';
import { SESSIONS_VARIABLE, serving, sessionLaunch, waitUntil } from './session-launch.mts';
import { EXECUTABLE_MODE, fakeSessionEngine } from './test-support/fake-session-engine.mts';

const NOW = 1_700_000_000_000;
const projectWith = useTempProjects('nitpicker-session-launch-');

function recording(): { launch: EngineLaunch; calls: string[][] } {
  const calls: string[][] = [];
  const launch: EngineLaunch = (argumentList) => {
    calls.push([...argumentList]);
    return () => ({ status: 0, stdout: '', stderr: '' });
  };
  return { launch, calls };
}

function lines(file: string): string[] {
  return existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter(Boolean) : [];
}

describe('sessionLaunch', () => {
  const opened: string[] = [];
  afterEach(() => {
    for (const directory of opened.splice(0)) {
      stopSessions(directory);
    }
  });

  it('passes every call on as it came when the build has no sessions folder', () => {
    const { launch, calls } = recording();

    sessionLaunch(launch, {})(['--jdk', 'j', 'java-module', 'request.json'], {
      binary: 'unused',
      environment: {},
    })();

    expect(calls).toEqual([['--jdk', 'j', 'java-module', 'request.json']]);
  });

  it('starts one session per settings and hands the request to it', () => {
    const root = projectWith({ keep: '' });
    const { binary, log } = fakeSessionEngine(root);
    const sessions = openBuildSessions({});
    opened.push(sessions?.directory ?? '');
    const { launch, calls } = recording();
    const variables = { [SESSIONS_VARIABLE]: sessions?.directory };
    const hand = sessionLaunch(launch, variables);
    const options = { binary, environment: {} };

    hand(['--jdk', 'j', 'java-module', 'one.json'], options)();
    hand(['--jdk', 'j', 'java-module', 'two.json'], options)();
    hand(['--jdk', 'j', '--synthetic-parameter-names', 'java-module', 'three.json'], options)();
    hand(['cpd', '--report', 'r'], options)();

    const folders = calls.map((call) => call[call.indexOf('--session') + 1]);
    expect(folders[0]).toBe(folders[1]);
    expect(folders[2]).not.toBe(folders[0]);
    expect(
      calls.map((call) => call.filter((word) => word !== folders[0] && word !== folders[2])),
    ).toEqual([
      ['--jdk', 'j', 'java-module', '--session', 'one.json'],
      ['--jdk', 'j', 'java-module', '--session', 'two.json'],
      ['--jdk', 'j', '--synthetic-parameter-names', 'java-module', '--session', 'three.json'],
      ['cpd', '--report', 'r'],
    ]);
    expect(lines(log).filter((line) => line.includes('session --inbox'))).toHaveLength(2);
  });

  it('runs the call as it came when the session does not come up', () => {
    const root = projectWith({ keep: '' });
    const binary = path.join(root, 'no-such-engine');
    const sessions = openBuildSessions({});
    opened.push(sessions?.directory ?? '');
    const { launch, calls } = recording();

    sessionLaunch(launch, { [SESSIONS_VARIABLE]: sessions?.directory })(
      ['java-module', 'request.json'],
      { binary, environment: {} },
    )();

    expect(calls).toEqual([['java-module', 'request.json']]);
  });

  it('marks a session that wrote nothing as failed and runs the call as it came', () => {
    const root = projectWith({ keep: '' });
    const binary = path.join(root, 'silent');
    writeFileSync(binary, '#!/bin/sh\nexit 0\n');
    chmodSync(binary, EXECUTABLE_MODE);
    const sessions = openBuildSessions({});
    const directory = sessions?.directory ?? '';
    opened.push(directory);
    const { launch, calls } = recording();

    sessionLaunch(
      launch,
      { [SESSIONS_VARIABLE]: directory },
      1,
    )(['java-module', 'request.json'], {
      binary,
      environment: {},
    })();

    expect(calls).toEqual([['java-module', 'request.json']]);
    expect(
      readdirSync(directory).map((name) => existsSync(path.join(directory, name, 'failed'))),
    ).toEqual([true]);
  });

  it('does not start a session in a folder that already exists', () => {
    const root = projectWith({ keep: '' });
    const { binary, log } = fakeSessionEngine(root);
    const sessions = openBuildSessions({});
    const directory = sessions?.directory ?? '';
    opened.push(directory);
    const key = createHash('sha256')
      .update(JSON.stringify([[], process.cwd(), undefined]))
      .digest('hex')
      .slice(0, 16);
    mkdirSync(path.join(directory, key));
    writeFileSync(path.join(directory, key, 'failed'), '');
    const { launch, calls } = recording();

    sessionLaunch(launch, { [SESSIONS_VARIABLE]: directory })(['java-module', 'request.json'], {
      binary,
      environment: {},
    })();

    expect(calls).toEqual([['java-module', 'request.json']]);
    expect(lines(log)).toEqual([]);
  });
});

describe('serving and waiting', () => {
  it('does not serve a session whose file names no process number', () => {
    const folder = projectWith({ 'session.json': JSON.stringify({ pid: 'none' }) });

    expect(serving(folder)).toBe(false);
  });

  it('gives the final answer of the check when it never holds within the time', () => {
    const answers = [false];

    expect(waitUntil(() => answers.shift() ?? true, 1)).toBe(true);
    expect(waitUntil(() => false, 1)).toBe(false);
  });
});

describe('build sessions', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('tells every session to finish and removes the folder', () => {
    const root = projectWith({ keep: '' });
    const { binary } = fakeSessionEngine(root);
    const variables: NodeJS.ProcessEnv = {};
    const sessions = openBuildSessions(variables);
    expect(variables[SESSIONS_VARIABLE]).toBe(sessions?.directory);
    sessionLaunch(recording().launch, variables)(['java-module', 'request.json'], {
      binary,
      environment: {},
    })();

    sessions?.stop();

    expect(existsSync(sessions?.directory ?? '')).toBe(false);
    expect(variables[SESSIONS_VARIABLE]).toBeUndefined();
  });

  it('does not wait for, or hand requests to, a session that died', () => {
    const sessions = openBuildSessions({});
    const directory = sessions?.directory ?? '';
    const dead = path.join(directory, 'dead');
    mkdirSync(dead);
    writeFileSync(path.join(dead, 'session.json'), JSON.stringify({ pid: 2 ** 22 + 1 }));
    writeFileSync(path.join(dead, 'alive'), '0');

    sessions?.stop();

    expect(existsSync(directory)).toBe(false);
  });

  it('keeps the folder of a session that is still serving', () => {
    vi.useFakeTimers({ toFake: ['Date'], now: NOW });
    const sessions = openBuildSessions({});
    const directory = sessions?.directory ?? '';
    const busy = path.join(directory, 'busy');
    mkdirSync(busy);
    writeFileSync(path.join(busy, 'session.json'), JSON.stringify({ pid: process.pid }));
    writeFileSync(path.join(busy, 'alive'), String(NOW));

    stopSessions(directory, 100);

    expect(readdirSync(busy).sort()).toEqual(['alive', 'finish', 'session.json']);
    rmSync(directory, { recursive: true, force: true });
    sessions?.stop();
  });

  it('stops nothing in a folder that does not exist', () => {
    const missing = path.join(projectWith({ keep: '' }), 'never-made');

    stopSessions(missing);

    expect(existsSync(missing)).toBe(false);
  });

  it('does not open a second folder inside one, or when switched off', () => {
    expect(openBuildSessions({ [SESSIONS_VARIABLE]: '/somewhere' })).toBeUndefined();
    expect(openBuildSessions({ NITPICKER_NO_ENGINE_SESSIONS: '1' })).toBeUndefined();
  });
});
