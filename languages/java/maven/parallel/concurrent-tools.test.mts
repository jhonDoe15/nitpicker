import { readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryTrees } from '../../test-support/temporary-trees.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { runToolsConcurrently } from './concurrent-tools.mts';
import { stopToolCalls } from './calls/tool-calls.mts';
import { callUntyped } from '../../adapters/typed/java-values.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import {
  failWith,
  writeJavaOptions,
  writeMarker,
  writeProcessId,
  writeEnvironmentValue,
} from './test-support/marker-tools.mts';
import { toolHeapFlags } from './slots/tool-slots.mts';

const TOOLS_URL = checkoutModuleUrl(new URL('test-support/marker-tools.mjs', import.meta.url)).href;
type Task = {
  readonly run: unknown;
  readonly url?: string;
  readonly name?: string;
  readonly options: Readonly<Record<string, string>>;
};

const trees = temporaryTrees('nitpicker-concurrent-tools-');

afterEach(() => {
  stopToolCalls();
  trees.cleanup();
  vi.unstubAllEnvs();
});

function markerTasks(count: number): Task[] {
  const root = trees.tree();
  return Array.from({ length: count }, (_, index) => ({
    run: writeMarker,
    url: TOOLS_URL,
    name: 'writeMarker',
    options: { file: path.join(root, `marker-${String(index)}`), text: `tool ${String(index)}` },
  }));
}

function failing(message: string): Task {
  return { run: failWith, url: TOOLS_URL, name: 'failWith', options: { message } };
}

function markers(tasks: readonly Task[]): string[] {
  return tasks.map(({ options }) => readFileSync(textOf(options['file']), 'utf8'));
}

describe('runToolsConcurrently', () => {
  it('runs every tool in a process of its own', () => {
    const tasks = markerTasks(9);

    callUntyped(runToolsConcurrently, tasks, {});

    expect(markers(tasks)).toEqual(tasks.map((_, index) => `tool ${String(index)}`));
  });

  it('throws the error of the first failing tool in task order', () => {
    const tasks = [...markerTasks(1), failing('first failure'), failing('second failure')];

    expect(() => {
      callUntyped(runToolsConcurrently, tasks, {});
    }).toThrow(new Error('first failure'));
    expect(markers(tasks.slice(0, 1))).toEqual(['tool 0']);
  });

  it('runs the tools under a supervisor when the long-lived processes are off', () => {
    vi.stubEnv('NITPICKER_NODE_CALLS_OFF', '1');
    const tasks = markerTasks(3);

    expect(() => {
      callUntyped(runToolsConcurrently, [...tasks, failing('supervised failure')], {});
    }).toThrow(new Error('supervised failure'));
    expect(markers(tasks)).toEqual(['tool 0', 'tool 1', 'tool 2']);
  });

  it('sizes the heap of the JVMs a tool starts by the number of tools at once', () => {
    const file = path.join(trees.tree(), 'java-options');
    const task = {
      run: writeJavaOptions,
      url: TOOLS_URL,
      name: 'writeJavaOptions',
      options: { file },
    };
    vi.stubEnv('JDK_JAVA_OPTIONS', '-Dfile.encoding=UTF-8');

    callUntyped(runToolsConcurrently, [task], {});

    expect(readFileSync(file, 'utf8')).toBe(
      [...toolHeapFlags(), '-Dfile.encoding=UTF-8'].join(' '),
    );
  });

  it('serves the tools of every module from the same long-lived Node processes', () => {
    const root = trees.tree();
    const batch = (module: string) =>
      [0, 1].map((index) => ({
        run: writeProcessId,
        url: TOOLS_URL,
        name: 'writeProcessId',
        options: { file: path.join(root, `${module}-${String(index)}`) },
      }));
    const first = batch('first');
    const second = batch('second');

    callUntyped(runToolsConcurrently, first, {});
    callUntyped(runToolsConcurrently, second, {});

    const servers = new Set(markers([...first, ...second]));
    expect(servers.has(String(process.pid))).toBe(false);
    expect(servers.size).toBeLessThanOrEqual(2);
  });

  it('gives each module the environment of this process as it is then', () => {
    const root = trees.tree();
    const task = (module: string) => ({
      run: writeEnvironmentValue,
      url: TOOLS_URL,
      name: 'writeEnvironmentValue',
      options: { file: path.join(root, module), name: 'NITPICKER_TOOL_VALUE' },
    });
    vi.stubEnv('NITPICKER_TOOL_VALUE', 'first');
    const first = task('first');
    callUntyped(runToolsConcurrently, [first], {});
    vi.unstubAllEnvs();
    const second = task('second');

    callUntyped(runToolsConcurrently, [second], {});

    expect(markers([first, second])).toEqual(['first', '(unset)']);
  });

  it('runs the tools in order in this process with an injected spawn', () => {
    const calls: unknown[][] = [];
    const spawn = vi.fn();
    const tasks = ['a', 'b'].map((name) => ({
      run: (options: unknown) => {
        calls.push([name, fieldOf(options, 'spawn')]);
      },
      options: {},
    }));

    callUntyped(runToolsConcurrently, tasks, { spawn });

    expect(calls).toEqual([
      ['a', spawn],
      ['b', spawn],
    ]);
  });
});

describe("the engine's log", () => {
  it('is not passed to a tool process, which runs the code of the project', () => {
    const file = path.join(trees.tree(), 'log-name');
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', '/log');
    const task = {
      run: writeEnvironmentValue,
      url: TOOLS_URL,
      name: 'writeEnvironmentValue',
      options: { file, name: 'NITPICKER_ENGINE_CRASHES' },
    };

    callUntyped(runToolsConcurrently, [task, task], {});

    expect(readFileSync(file, 'utf8')).not.toContain('/log');
  });
});
