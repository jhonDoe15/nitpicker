import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineRun } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import {
  EFFECTS_ENGINE_REQUEST,
  finishGradleEffects,
  startGradleEffects,
  submitGradleEffects,
} from './gradle-effects.mts';
import { requestedOutputs } from './test-support/requested-outputs.mts';

const projectWith = useTempProjects('nitpicker-gradle-effects-');

function deferredModule(root: string, name: string, javaHome: string): string {
  const reportRoot = path.join(root, 'reports', name);
  const input = path.join(reportRoot, 'effects-engine-input.txt');
  writeFileSync(input, `main ${root}/${name}/classes\nclasspath /lib.jar\n`);
  writeFileSync(
    path.join(reportRoot, EFFECTS_ENGINE_REQUEST),
    JSON.stringify({
      input,
      output: path.join(reportRoot, 'effects.json'),
      javaHome,
    }),
  );
  return reportRoot;
}

function setup() {
  const root = projectWith({
    'nitpicker-engine': '',
    'jdk/jmods/java.base.jmod': '',
    'old/lib/modules': '',
    'reports/a/.keep': '',
    'reports/b/.keep': '',
    'reports/c/.keep': '',
    'reports/plain/effects.json': '{}',
  });
  const jdk = path.join(root, 'jdk');
  const roots = [
    deferredModule(root, 'a', jdk),
    deferredModule(root, 'b', jdk),
    deferredModule(root, 'c', path.join(root, 'old')),
    path.join(root, 'reports', 'plain'),
  ];
  return { root, roots, environment: { NITPICKER_ENGINE: path.join(root, 'nitpicker-engine') } };
}

type Started = { readonly modules: string[]; readonly jdk: unknown };

function engine(started: Started[], status = 0) {
  return (argumentList: readonly string[]): EngineRun => {
    const outputs = requestedOutputs(argumentList);
    const jdk = argumentList.indexOf('--jdk');
    started.push({ modules: outputs, jdk: jdk < 0 ? undefined : argumentList[jdk + 1] });
    if (status === 0) {
      for (const output of outputs) {
        writeFileSync(output, '{"engine":true}\n');
      }
    }
    return { status, stdout: '', stderr: status === 0 ? '' : 'failed' };
  };
}

describe('finishGradleEffects', () => {
  it('runs the deferred modules in one engine run per JDK and cleans up the requests', () => {
    const { root, roots, environment } = setup();
    const started: Started[] = [];

    finishGradleEffects(roots, { environment, run: engine(started) });

    expect(started).toEqual([
      {
        modules: ['a', 'b'].map((name) => path.join(root, 'reports', name, 'effects.json')),
        jdk: path.join(root, 'jdk'),
      },
      { modules: [path.join(root, 'reports', 'c', 'effects.json')], jdk: path.join(root, 'old') },
    ]);
    expect(readFileSync(path.join(roots[0] ?? '', 'effects.json'), 'utf8')).toBe(
      '{"engine":true}\n',
    );
    expect(readFileSync(path.join(roots[3] ?? '', 'effects.json'), 'utf8')).toBe('{}');
    expect(
      roots.flatMap((reportRoot) =>
        [EFFECTS_ENGINE_REQUEST, 'effects-engine-input.txt'].filter((name) =>
          existsSync(path.join(reportRoot, name)),
        ),
      ),
    ).toEqual([]);
  });

  it('reports every module of a failed engine run as not run, with the reason', () => {
    const { roots, environment } = setup();

    finishGradleEffects(roots.slice(0, 2), { environment, run: engine([], 2) });

    expect(
      roots
        .slice(0, 2)
        .map((reportRoot) =>
          fieldOf(
            parseJson(readFileSync(path.join(reportRoot, 'effects.json'), 'utf8')),
            'unavailable',
          ),
        ),
    ).toEqual([
      'The effects rules did not run: the engine failed: failed',
      'The effects rules did not run: the engine failed: failed',
    ]);
  });

  it('reports the rules as not run when the engine is off, with no Java fallback', () => {
    const { roots } = setup();
    const started: Started[] = [];

    finishGradleEffects(roots.slice(0, 1), {
      environment: { NITPICKER_ENGINE: 'off' },
      run: engine(started),
    });

    expect(started).toEqual([]);
    expect(parseJson(readFileSync(path.join(roots[0] ?? '', 'effects.json'), 'utf8'))).toEqual({
      unavailable:
        'The effects rules did not run: they run on the nitpicker engine, and it is off (NITPICKER_ENGINE=off) or has no binary for this platform',
    });
    expect(existsSync(path.join(roots[0] ?? '', EFFECTS_ENGINE_REQUEST))).toBe(false);
  });

  it('reports a module whose engine request cannot be read as unavailable and goes on', () => {
    const { roots, environment } = setup();
    const started: Started[] = [];
    const missing = path.join(roots[0] ?? '', 'effects-engine-input.txt');
    rmSync(missing);

    finishGradleEffects(roots.slice(0, 2), { environment, run: engine(started) });

    expect(started.map(({ modules }) => modules.length)).toEqual([1]);
    expect(
      textOf(
        fieldOf(
          parseJson(readFileSync(path.join(roots[0] ?? '', 'effects.json'), 'utf8')),
          'unavailable',
        ),
      ),
    ).toBe(
      `The effects rules did not run: its Gradle request could not be read: ENOENT: no such file or directory, open '${missing}'`,
    );
    expect(existsSync(path.join(roots[0] ?? '', EFFECTS_ENGINE_REQUEST))).toBe(false);
  });
});

describe('submitGradleEffects', () => {
  it('sends nothing for a report folder that holds no request', () => {
    const { roots } = setup();

    expect(submitGradleEffects(roots[3] ?? '', [])).toBe(false);
  });
});

describe('startGradleEffects', () => {
  it('starts one engine per JDK at once and leaves the reports and the cleanup to the join', () => {
    const { roots, environment } = setup();
    const started: Started[] = [];
    const run = engine(started);
    const launch = (argumentList: readonly string[]) => {
      started.push({ modules: [], jdk: 'launched' });
      return () => run(argumentList);
    };

    const join = startGradleEffects(roots.slice(0, 3), { environment, launch });
    const beforeJoin = {
      launched: started.length,
      requests: roots
        .slice(0, 3)
        .map((root) => existsSync(path.join(root, EFFECTS_ENGINE_REQUEST))),
      reports: roots.slice(0, 3).map((root) => existsSync(path.join(root, 'effects.json'))),
    };
    join();

    expect(beforeJoin).toEqual({
      launched: 2,
      requests: [true, true, true],
      reports: [false, false, false],
    });
    expect(
      roots
        .slice(0, 3)
        .map((root) => [
          readFileSync(path.join(root, 'effects.json'), 'utf8'),
          existsSync(path.join(root, EFFECTS_ENGINE_REQUEST)),
        ]),
    ).toEqual([
      ['{"engine":true}\n', false],
      ['{"engine":true}\n', false],
      ['{"engine":true}\n', false],
    ]);
  });
});
