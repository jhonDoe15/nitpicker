import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineRun } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { effectsOnEngine, effectsRequest } from './effects-engine.mts';

const projectWith = useTempProjects('nitpicker-effects-engine-');

type Call = { readonly argumentList: readonly string[]; readonly environment: unknown };

function setup() {
  const root = projectWith({
    'nitpicker-engine': '',
    'jdk/jmods/java.base.jmod': '',
    'a/classes/.keep': '',
    'b/classes/.keep': '',
  });
  const modules = ['a', 'b'].map((id) => ({
    id,
    lines: [`main ${root}/${id}/classes`, 'option batchFetchSize=16'],
    output: path.join(root, id, 'effects.json'),
  }));
  return {
    root,
    modules,
    context: {
      javaHome: path.join(root, 'jdk'),
      environment: { NITPICKER_ENGINE: path.join(root, 'nitpicker-engine') },
    },
  };
}

function writing(calls: Call[], written: (request: unknown) => string = () => '{}\n') {
  return (argumentList: readonly string[], options: { readonly environment: unknown }) => {
    calls.push({ argumentList, environment: options.environment });
    const request = parseJson(readFileSync(argumentList[1] ?? '', 'utf8'));
    for (const module of listOf(fieldOf(request, 'modules'))) {
      writeFileSync(textOf(fieldOf(module, 'output')), written(request));
    }
    return { status: 0, stdout: '', stderr: '' };
  };
}

function logged(): { readonly lines: string[]; write(text: string): void } {
  const lines: string[] = [];
  return { lines, write: (text: string) => lines.push(text) };
}

describe('effectsRequest', () => {
  it('turns the input lines of the ASM pass into one engine module each', () => {
    const request = effectsRequest([
      {
        id: 'm',
        lines: [
          'main /c d',
          'resources /r',
          'classpath /a.jar',
          'dependency /a.jar',
          'option timeBudgetSeconds=9',
          'option flag',
          'option key=a=b',
          'unknown x',
          'main',
        ],
        output: '/m/effects.json',
      },
    ]);

    expect(parseJson(request)).toEqual({
      modules: [
        {
          id: 'm',
          main: ['/c d'],
          classpath: ['/a.jar'],
          dependency: ['/a.jar'],
          resources: ['/r'],
          options: { timeBudgetSeconds: '9', flag: '', key: 'a=b' },
          output: '/m/effects.json',
        },
      ],
    });
  });
});

describe('effectsOnEngine', () => {
  it('analyses every module in one engine run pointed at the JDK', () => {
    const { modules, context } = setup();
    const calls: Call[] = [];

    expect(effectsOnEngine(modules, context, { run: writing(calls) })).toBe(true);
    expect(calls).toHaveLength(1);
    expect(calls[0]?.argumentList[0]).toBe('effects');
    expect(calls[0]?.environment).toMatchObject({ NITPICKER_JDK: context.javaHome });
    expect(modules.map(({ output }) => readFileSync(output, 'utf8'))).toEqual(['{}\n', '{}\n']);
    expect(existsSync(calls[0]?.argumentList[1] ?? '')).toBe(false);
  });

  it('leaves the modules to the ASM pass when the engine is off', () => {
    const { modules, context } = setup();
    const calls: Call[] = [];
    const environment = { NITPICKER_ENGINE: 'off' };

    expect(effectsOnEngine(modules, { ...context, environment }, { run: writing(calls) })).toBe(
      false,
    );
    expect(calls).toEqual([]);
  });

  it('leaves the modules to the ASM pass when the engine cannot read the JDK classes', () => {
    const { root, modules, context } = setup();
    const calls: Call[] = [];
    const javaHome = path.join(root, 'jre');

    expect(effectsOnEngine(modules, { ...context, javaHome }, { run: writing(calls) })).toBe(false);
    expect(calls).toEqual([]);
  });

  it('removes what a failed engine run wrote and says why the ASM pass runs', () => {
    const { modules, context } = setup();
    const log = logged();
    writeFileSync(modules[0]?.output ?? '', 'stale');
    const failing = (): EngineRun => {
      writeFileSync(modules[1]?.output ?? '', '{');
      return { status: 2, stdout: '', stderr: 'nitpicker-engine effects: boom\n' };
    };

    expect(effectsOnEngine(modules, context, { run: failing, log })).toBe(false);
    expect(modules.map(({ output }) => existsSync(output))).toEqual([false, false]);
    expect(log.lines).toEqual([
      'nitpicker: the engine did not run the effects rules, the ASM pass runs them: nitpicker-engine effects: boom\n',
    ]);
  });

  it('falls back when the engine leaves a module without a readable report', () => {
    const { modules, context } = setup();
    const log = logged();
    const calls: Call[] = [];
    const partial = (
      argumentList: readonly string[],
      options: { readonly environment: unknown },
    ) => {
      const result = writing(calls)(argumentList, options);
      writeFileSync(modules[1]?.output ?? '', 'not json');
      return result;
    };

    expect(effectsOnEngine(modules, context, { run: partial, log })).toBe(false);
    expect(modules.map(({ output }) => existsSync(output))).toEqual([false, false]);
    expect(log.lines).toHaveLength(1);
  });
});
