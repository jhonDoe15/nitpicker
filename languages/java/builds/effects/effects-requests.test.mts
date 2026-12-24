import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineRun } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { awaitSessionEffects, requestIdOf, submitEffectsModule } from './effects-requests.mts';
import { EFFECTS_ENGINE_REQUEST, finishGradleEffects } from './gradle-effects.mts';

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
    const request = parseJson(readFileSync(argumentList[1] ?? '', 'utf8'));
    const outputs = listOf(fieldOf(request, 'modules')).map((module) =>
      textOf(fieldOf(module, 'output')),
    );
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

describe('startGradleEffects with an engine session', () => {
  it('starts no engine when the session wrote every report', () => {
    const { root, session, environment } = setup();
    const roots = ['a', 'b'].map((name) => moduleIn(root, name, session));
    for (const reportRoot of roots) {
      answered(reportRoot);
    }
    const started: number[] = [];

    finishGradleEffects(roots, { environment, run: recordingRun(started) });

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

    finishGradleEffects(roots, { environment, run: recordingRun(started) });

    expect(started).toEqual([2]);
  });

  it('runs every module of the JDK together when one never reached the session', () => {
    const { root, session, environment } = setup();
    const roots = [moduleIn(root, 'a', session), moduleIn(root, 'b', undefined)];
    answered(roots[0] ?? '');
    const started: number[] = [];

    finishGradleEffects(roots, { environment, run: recordingRun(started) });

    expect(started).toEqual([2]);
  });
});
