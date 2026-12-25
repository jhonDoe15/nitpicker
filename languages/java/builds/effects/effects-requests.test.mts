import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  openBuildSessions,
  stopSessions,
} from '../../../../shared/engine/module/session/build-sessions.mts';
import { SESSIONS_VARIABLE } from '../../../../shared/engine/module/session/session-launch.mts';
import { fakeSessionEngine } from '../../../../shared/engine/module/session/test-support/fake-session-engine.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineRun } from '../../../../shared/engine/engine-run.mts';
import { parseJson } from '../../../../shared/values/readers.mts';
import {
  awaitSessionEffects,
  effectsSession,
  requestIdOf,
  submitEffectsModule,
} from './effects-requests.mts';
import { EFFECTS_ENGINE_REQUEST, startGradleEffects } from './gradle-effects.mts';
import { requestedOutputs } from './test-support/requested-outputs.mts';

const projectWith = useTempProjects('nitpicker-effects-requests-');

function moduleIn(root: string, name: string, session: string | undefined): string {
  const reportRoot = path.join(root, name);
  const input = path.join(reportRoot, 'effects-engine-input.txt');
  writeFileSync(input, `main ${reportRoot}/classes\n`);
  writeFileSync(
    path.join(reportRoot, EFFECTS_ENGINE_REQUEST),
    JSON.stringify({
      input,
      output: path.join(reportRoot, 'effects.json'),
      javaHome: path.join(root, 'jdk'),
      ...(session === undefined ? {} : { session }),
    }),
  );
  return reportRoot;
}

function setup() {
  const root = projectWith({
    'nitpicker-engine': '',
    'jdk/jmods/java.base.jmod': '',
    'session/.keep': '',
    'a/.keep': '',
    'b/.keep': '',
  });
  const environment = { NITPICKER_ENGINE: path.join(root, 'nitpicker-engine') };
  return { root, session: path.join(root, 'session'), environment };
}

function recordingRun(started: number[]) {
  return (argumentList: readonly string[]): EngineRun => {
    const outputs = requestedOutputs(argumentList);
    started.push(outputs.length);
    for (const output of outputs) {
      writeFileSync(output, '{"run":true}\n');
    }
    return { status: 0, stdout: '', stderr: '' };
  };
}

function answered(reportRoot: string, output = '{"session":true}\n'): void {
  writeFileSync(path.join(reportRoot, 'effects.json'), output);
}

const NOW = 1_700_000_000_000;

describe('effectsSession', () => {
  const opened: string[] = [];
  afterEach(() => {
    for (const directory of opened.splice(0)) {
      stopSessions(directory);
    }
  });

  it('gives the folder of the session it starts for the JDK', () => {
    const { root } = setup();
    const { binary, log } = fakeSessionEngine(root);
    const directory = openBuildSessions({})?.directory ?? '';
    opened.push(directory);
    const javaHome = path.join(root, 'jdk');
    const environment = { NITPICKER_ENGINE: binary };

    const folder = effectsSession({ javaHome, environment }, { [SESSIONS_VARIABLE]: directory });

    expect(readdirSync(directory).map((name) => path.join(directory, name))).toEqual([folder]);
    expect(readFileSync(log, 'utf8')).toBe(`--jdk ${javaHome} session --inbox ${String(folder)}\n`);
  });

  it.each([
    ['the engine is missing', 'no-engine', 'jdk'],
    ['the engine cannot read the JDK', 'nitpicker-engine', 'no-jdk'],
  ])('gives nothing when %s', (_, engine, jdk) => {
    const { root, session } = setup();
    const environment = { NITPICKER_ENGINE: path.join(root, engine) };
    const javaHome = path.join(root, jdk);

    expect(
      effectsSession({ javaHome, environment }, { [SESSIONS_VARIABLE]: session }),
    ).toBeUndefined();
    expect(readdirSync(session)).toEqual(['.keep']);
  });
});

describe('submitEffectsModule', () => {
  it('writes one whole request that names the needed modules by their request ids', () => {
    const { root, session } = setup();
    const output = path.join(root, 'a', 'effects.json');
    writeFileSync(output, 'stale');

    submitEffectsModule(session, {
      id: '/reports/a',
      lines: ['main /classes', 'dependency /lib'],
      output,
      needs: ['/reports/b'],
    });

    const id = requestIdOf('/reports/a');
    const file = `${id}.effects-module.json`;
    expect(readdirSync(session).filter((name) => name !== '.keep')).toEqual([file]);
    expect(parseJson(readFileSync(path.join(session, file), 'utf8'))).toEqual({
      id,
      main: ['/classes'],
      classpath: [],
      dependency: ['/lib'],
      resources: [],
      options: {},
      needs: [requestIdOf('/reports/b')],
      output,
    });
    expect(existsSync(output)).toBe(false);
  });
});

describe('awaitSessionEffects', () => {
  it('does not wait for a session that is gone, and asks for every report to be whole', () => {
    const { root, session } = setup();
    const outputs = ['a', 'b'].map((name) => path.join(root, name, 'effects.json'));
    const modules = outputs.map((output) => ({ id: output, lines: [], output }));
    writeFileSync(outputs[0] ?? '', '{}');

    expect(awaitSessionEffects(session, modules)).toBe(false);
    writeFileSync(outputs[1] ?? '', '{"cut');
    expect(awaitSessionEffects(session, modules)).toBe(false);
    writeFileSync(outputs[1] ?? '', '{}');
    expect(awaitSessionEffects(session, modules)).toBe(true);
  });
});

describe('awaitSessionEffects when a finished build gives up', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('removes the folder of a session that never answers, which ends it', () => {
    vi.useFakeTimers({ toFake: ['Date'], now: NOW });
    const { root, session } = setup();
    writeFileSync(path.join(session, 'session.json'), JSON.stringify({ pid: process.pid }));
    writeFileSync(path.join(session, 'alive'), String(NOW));
    const output = path.join(root, 'a', 'effects.json');
    const modules = [{ id: output, lines: [], output }];

    expect(awaitSessionEffects(session, modules, 50)).toBe(false);
    expect(existsSync(session)).toBe(true);
    writeFileSync(path.join(session, 'finish'), '');
    expect(awaitSessionEffects(session, modules, 50)).toBe(false);
    expect(existsSync(session)).toBe(false);
  });

  it('keeps the folder of a session that answered and is still ending', () => {
    vi.useFakeTimers({ toFake: ['Date'], now: NOW });
    const { session } = setup();
    writeFileSync(path.join(session, 'session.json'), JSON.stringify({ pid: process.pid }));
    writeFileSync(path.join(session, 'alive'), String(NOW));
    writeFileSync(path.join(session, 'finish'), '');

    expect(awaitSessionEffects(session, [])).toBe(true);
    expect(existsSync(session)).toBe(true);
  });
});

describe('awaitSessionEffects after the session ended', () => {
  it.each([
    ['removes the sessions folder with its last session', [], false],
    ['keeps the sessions folder while it holds another session', ['other/.keep'], true],
  ])('%s', (_name, others, kept) => {
    const files = ['sessions/one/finish', ...others.map((other) => `sessions/${other}`)];
    const root = projectWith(Object.fromEntries(files.map((file) => [file, ''])));
    const session = path.join(root, 'sessions', 'one');

    awaitSessionEffects(session, []);

    expect([existsSync(session), existsSync(path.dirname(session))]).toEqual([false, kept]);
  });
});

describe('startGradleEffects with an engine session', () => {
  it('starts no engine when the session wrote every report', () => {
    const { root, session, environment } = setup();
    const roots = ['a', 'b'].map((name) => moduleIn(root, name, session));
    for (const reportRoot of roots) {
      answered(reportRoot);
    }
    const started: number[] = [];

    startGradleEffects(roots, { environment, run: recordingRun(started) })();

    expect(started).toEqual([]);
    expect(readFileSync(path.join(roots[0] ?? '', 'effects.json'), 'utf8')).toBe(
      '{"session":true}\n',
    );
    expect(existsSync(path.join(roots[0] ?? '', EFFECTS_ENGINE_REQUEST))).toBe(false);
  });

  it('runs every module of the JDK together when the session left one report out', () => {
    const { root, session, environment } = setup();
    const roots = ['a', 'b'].map((name) => moduleIn(root, name, session));
    answered(roots[0] ?? '');
    const started: number[] = [];

    startGradleEffects(roots, { environment, run: recordingRun(started) })();

    expect(started).toEqual([2]);
  });

  it('runs every module of the JDK together when one never reached the session', () => {
    const { root, session, environment } = setup();
    const roots = [moduleIn(root, 'a', session), moduleIn(root, 'b', undefined)];
    answered(roots[0] ?? '');
    const started: number[] = [];

    startGradleEffects(roots, { environment, run: recordingRun(started) })();

    expect(started).toEqual([2]);
  });
});
