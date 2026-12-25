import { chmodSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineRun } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { effectsRequest, startEffectsOnEngine } from './effects-engine.mts';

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

function unavailableTexts(modules: readonly { readonly output: string }[]): unknown[] {
  return modules.map(({ output }) =>
    fieldOf(parseJson(readFileSync(output, 'utf8')), 'unavailable'),
  );
}

function failedFlags(modules: readonly { readonly output: string }[]): unknown[] {
  return modules.map(({ output }) => fieldOf(parseJson(readFileSync(output, 'utf8')), 'failed'));
}

/** A stand-in engine binary that writes an empty report for each module of its request. */
function writeEngineScript(binary: string): void {
  const script = [
    `#!${process.execPath}`,
    "const { readFileSync, writeFileSync } = require('node:fs');",
    'const request = JSON.parse(readFileSync(process.argv[3], "utf8"));',
    'for (const { output } of request.modules) writeFileSync(output, "{}\\n");',
  ].join('\n');
  writeFileSync(binary, script);
  chmodSync(binary, 0o755);
}

describe('effectsRequest', () => {
  it('turns the input lines of a module into one engine module each', () => {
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

describe('startEffectsOnEngine joined at once', () => {
  it('analyses every module in one engine run pointed at the JDK', () => {
    const { modules, context } = setup();
    const calls: Call[] = [];

    startEffectsOnEngine(modules, context, { run: writing(calls) })();
    expect(calls).toHaveLength(1);
    expect(calls[0]?.argumentList[0]).toBe('effects');
    expect(calls[0]?.argumentList.slice(2)).toEqual(['--jdk', context.javaHome]);
    expect(fieldOf(calls[0]?.environment, 'NITPICKER_JDK')).toBeUndefined();
    expect(modules.map(({ output }) => readFileSync(output, 'utf8'))).toEqual(['{}\n', '{}\n']);
    expect(existsSync(calls[0]?.argumentList[1] ?? '')).toBe(false);
  });

  it('reports the rules as not run, in one line per module, when the engine is off', () => {
    const { modules, context } = setup();
    const calls: Call[] = [];
    const environment = { NITPICKER_ENGINE: 'off' };

    startEffectsOnEngine(modules, { ...context, environment }, { run: writing(calls) })();
    expect(calls).toEqual([]);
    expect(unavailableTexts(modules)).toEqual([
      'The effects rules did not run: they run on the nitpicker engine, and it is off (NITPICKER_ENGINE=off) or has no binary for this platform',
      'The effects rules did not run: they run on the nitpicker engine, and it is off (NITPICKER_ENGINE=off) or has no binary for this platform',
    ]);
    expect(failedFlags(modules)).toEqual([undefined, undefined]);
  });

  it('reports the rules as not run when there is no engine binary', () => {
    const { root, modules, context } = setup();
    const environment = { NITPICKER_ENGINE: path.join(root, 'missing-engine') };

    startEffectsOnEngine(modules, { ...context, environment }, { run: writing([]) })();
    expect(unavailableTexts(modules)[0]).toBe(
      'The effects rules did not run: they run on the nitpicker engine, and it is off (NITPICKER_ENGINE=off) or has no binary for this platform',
    );
  });

  it('reports the rules as not run when the engine cannot read the JDK classes', () => {
    const { root, modules, context } = setup();
    const calls: Call[] = [];
    const javaHome = path.join(root, 'jre');

    startEffectsOnEngine(modules, { ...context, javaHome }, { run: writing(calls) })();
    expect(calls).toEqual([]);
    expect(unavailableTexts(modules)[1]).toBe(
      `The effects rules did not run: the engine cannot read the classes of the JDK at ${javaHome}`,
    );
  });

  it('starts the engine binary itself when no runner is given', () => {
    const { modules, context } = setup();
    writeEngineScript(context.environment.NITPICKER_ENGINE);

    startEffectsOnEngine(modules, context)();
    expect(modules.map(({ output }) => readFileSync(output, 'utf8'))).toEqual(['{}\n', '{}\n']);
  });

  it('says so when the engine fails without a message', () => {
    const { modules, context } = setup();
    const silent = (): EngineRun => ({ status: 3, stdout: '', stderr: '' });

    startEffectsOnEngine(modules, context, { run: silent })();
    expect(unavailableTexts(modules)).toEqual([
      'The effects rules did not run: the engine failed: exit status 3',
      'The effects rules did not run: the engine failed: exit status 3',
    ]);
    expect(failedFlags(modules)).toEqual([true, true]);
  });

  it('reports the rules as not run when the engine succeeds but writes no report', () => {
    const { modules, context } = setup();
    const idle = (): EngineRun => ({ status: 0, stdout: '', stderr: '' });

    startEffectsOnEngine(modules, context, { run: idle })();
    expect(unavailableTexts(modules)[0]).toBe(
      `The effects rules did not run: the engine failed: it wrote no report to ${modules[0]?.output ?? ''}`,
    );
  });

  it('replaces what a failed engine run wrote with the reason', () => {
    const { modules, context } = setup();
    writeFileSync(modules[0]?.output ?? '', 'stale');
    const failing = (): EngineRun => {
      writeFileSync(modules[1]?.output ?? '', '{');
      return { status: 2, stdout: '', stderr: 'nitpicker-engine effects: boom\n' };
    };

    startEffectsOnEngine(modules, context, { run: failing })();
    expect(unavailableTexts(modules)).toEqual([
      'The effects rules did not run: the engine failed: nitpicker-engine effects: boom',
      'The effects rules did not run: the engine failed: nitpicker-engine effects: boom',
    ]);
  });

  it('reports every module as not run when the engine leaves one without a readable report', () => {
    const { modules, context } = setup();
    const calls: Call[] = [];
    const partial = (
      argumentList: readonly string[],
      options: { readonly environment: unknown },
    ) => {
      const result = writing(calls)(argumentList, options);
      writeFileSync(modules[1]?.output ?? '', 'not json');
      return result;
    };

    startEffectsOnEngine(modules, context, { run: partial })();
    expect(unavailableTexts(modules).every((text) => String(text).includes('engine failed'))).toBe(
      true,
    );
  });
});

describe('startEffectsOnEngine', () => {
  function detached(calls: Call[]) {
    const handles: number[] = [];
    const launch = (
      argumentList: readonly string[],
      options: { readonly environment: unknown },
    ) => {
      calls.push({ argumentList, environment: options.environment });
      return () => {
        handles.push(handles.length);
        return writing([])(argumentList, options);
      };
    };
    return { launch, handles };
  }

  it('starts the engine at once and leaves the reports to the join, which waits only once', () => {
    const { modules, context } = setup();
    const calls: Call[] = [];
    const { launch, handles } = detached(calls);

    const join = startEffectsOnEngine(modules, context, { launch });
    const beforeJoin = {
      started: calls.length,
      written: modules.map(({ output }) => existsSync(output)),
    };
    join();
    join();

    expect(beforeJoin).toEqual({ started: 1, written: [false, false] });
    expect(handles).toEqual([0]);
    expect(modules.map(({ output }) => readFileSync(output, 'utf8'))).toEqual(['{}\n', '{}\n']);
    expect(existsSync(calls[0]?.argumentList[1] ?? '')).toBe(false);
  });

  it('starts the engine binary itself in the background when no hook is given', () => {
    const { modules, context } = setup();
    writeEngineScript(context.environment.NITPICKER_ENGINE);

    startEffectsOnEngine(modules, context)();

    expect(modules.map(({ output }) => readFileSync(output, 'utf8'))).toEqual(['{}\n', '{}\n']);
  });

  it('reports every module as failed when the engine cannot be started', () => {
    const { modules, context } = setup();
    const launch = () => {
      throw new Error('spawn EAGAIN');
    };

    startEffectsOnEngine(modules, context, { launch })();

    expect(unavailableTexts(modules)).toEqual([
      'The effects rules did not run: the engine failed: spawn EAGAIN',
      'The effects rules did not run: the engine failed: spawn EAGAIN',
    ]);
    expect(failedFlags(modules)).toEqual([true, true]);
  });

  it('reports every module as failed when the detached engine did not finish in time', () => {
    const { modules, context } = setup();
    const late = () => (): EngineRun => ({
      status: undefined,
      stdout: '',
      stderr: 'the engine did not finish',
    });

    startEffectsOnEngine(modules, context, { launch: late })();

    expect(unavailableTexts(modules)[0]).toBe(
      'The effects rules did not run: the engine failed: the engine did not finish',
    );
  });
});
