import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineRun } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import type { AsmPassRun } from './asm-pass.mts';
import { EFFECTS_ENGINE_REQUEST, finishGradleEffects } from './gradle-effects.mts';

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
      java: `${javaHome}/bin/java`,
      javaHome,
      libraries: ['/asm.jar'],
      asm: '9.9',
      cwd: path.join(root, name),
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
  return (
    argumentList: readonly string[],
    options: { readonly environment: unknown },
  ): EngineRun => {
    const request = parseJson(readFileSync(argumentList[1] ?? '', 'utf8'));
    const outputs = listOf(fieldOf(request, 'modules')).map((module) =>
      textOf(fieldOf(module, 'output')),
    );
    started.push({ modules: outputs, jdk: fieldOf(options.environment, 'NITPICKER_JDK') });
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
    const passes: AsmPassRun[] = [];

    finishGradleEffects(roots, {
      environment,
      run: engine(started),
      asmPass: (run) => passes.push(run),
    });

    expect(started).toEqual([
      {
        modules: ['a', 'b'].map((name) => path.join(root, 'reports', name, 'effects.json')),
        jdk: path.join(root, 'jdk'),
      },
      { modules: [path.join(root, 'reports', 'c', 'effects.json')], jdk: path.join(root, 'old') },
    ]);
    expect(passes).toEqual([]);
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

  it('runs the ASM pass for each module of a failed engine run, as the Gradle task would', () => {
    const { root, roots, environment } = setup();
    const passes: AsmPassRun[] = [];
    const lines: string[] = [];
    const log = { write: (text: string) => lines.push(text) };

    finishGradleEffects(roots.slice(0, 2), {
      environment,
      log,
      run: engine([], 2),
      asmPass: (run) => {
        passes.push(run);
        writeFileSync(run.output, '{"asm":true}\n');
      },
    });

    expect(
      passes.map(({ lines, output, java, libraries, asm, cwd }) => ({
        lines,
        output,
        java,
        libraries,
        asm,
        cwd,
      })),
    ).toEqual(
      ['a', 'b'].map((name) => ({
        lines: [`main ${root}/${name}/classes`, 'classpath /lib.jar'],
        output: path.join(root, 'reports', name, 'effects.json'),
        java: `${root}/jdk/bin/java`,
        libraries: ['/asm.jar'],
        asm: '9.9',
        cwd: path.join(root, name),
      })),
    );
    expect(lines).toEqual([
      'nitpicker: the engine did not run the effects rules, the ASM pass runs them: failed\n',
    ]);
    expect(readFileSync(path.join(roots[1] ?? '', 'effects.json'), 'utf8')).toBe('{"asm":true}\n');
  });

  it('runs the ASM pass when the engine is off, and reports an ASM failure as unavailable rules', () => {
    const { roots } = setup();
    const started: Started[] = [];

    finishGradleEffects(roots.slice(0, 1), {
      environment: { NITPICKER_ENGINE: 'off' },
      run: engine(started),
      asmPass: () => {
        throw new Error('The effects engine failed with exit code 1: out of memory');
      },
    });

    expect(started).toEqual([]);
    expect(parseJson(readFileSync(path.join(roots[0] ?? '', 'effects.json'), 'utf8'))).toEqual({
      unavailable:
        'The effects engine failed with exit code 1: out of memory; its rules did not run',
    });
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
    ).toBe(`ENOENT: no such file or directory, open '${missing}'; its rules did not run`);
    expect(existsSync(path.join(roots[0] ?? '', EFFECTS_ENGINE_REQUEST))).toBe(false);
  });
});
