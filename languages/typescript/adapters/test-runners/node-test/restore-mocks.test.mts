import { pathToFileURL } from 'node:url';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { preload as untypedPreload, registerRestore as untypedRegister } from './restore-mocks.cjs';

const PRELOAD = path.join(import.meta.dirname, 'restore-mocks.cjs');

type Hook = () => void;

function fakeTestApi(mock: Record<string, unknown>) {
  const before: Hook[] = [];
  const after: Hook[] = [];
  return {
    mock,
    beforeEach: (hook: Hook) => before.push(hook),
    afterEach: (hook: Hook) => after.push(hook),
    before,
    after,
  };
}

function register(api: object): void {
  Reflect.apply(untypedRegister, undefined, [api]);
}

function inTest(api: ReturnType<typeof fakeTestApi>, body: () => void): void {
  api.before[0]?.();
  body();
  api.after[0]?.();
}

function make(mock: Record<string, unknown>, name: string, double: unknown): unknown {
  const factory = mock[name];
  return typeof factory === 'function' ? Reflect.apply(factory, mock, [double]) : undefined;
}

describe('the restoring of node:test doubles after each test', () => {
  it('restores, newest first, what a test made and nothing made outside it', () => {
    const restored: string[] = [];
    const double = (name: string) => {
      const context = { restore: () => restored.push(name) };
      return Object.assign(() => {}, { mock: context });
    };
    const api = fakeTestApi({ fn: (value: unknown) => value, method: 'no factory' });
    register(api);
    make(api.mock, 'fn', double('outside'));

    inTest(api, () => {
      make(api.mock, 'fn', double('first'));
      make(api.mock, 'fn', double('second'));
    });
    inTest(api, () => {});

    expect([restored, api.mock['method']]).toStrictEqual([['second', 'first'], 'no factory']);
  });

  it('restores a double with no mock context through itself and skips what cannot be restored', () => {
    const restored: unknown[] = [];
    const own = {
      restore(): void {
        restored.push(this);
      },
    };
    const api = fakeTestApi({ fn: (value: unknown) => value });
    register(api);

    inTest(api, () => {
      for (const value of [own, undefined, JSON.parse('null'), 1, { mock: 2 }, {}]) {
        make(api.mock, 'fn', value);
      }
    });

    expect(restored).toStrictEqual([own]);
  });
});

function preloaded(execArguments: string[], environment: Record<string, string> = {}) {
  const api = fakeTestApi({});
  const scheduled: Hook[] = [];
  const schedule = (step: Hook) => scheduled.push(step);
  Reflect.apply(untypedPreload, undefined, [
    { execArguments, environment, testApi: api, schedule },
  ]);
  return { api, scheduled, execArguments };
}

const OWN_URL = pathToFileURL(PRELOAD).href;

describe('the preload of the restoring', () => {
  it('registers at once and removes its own options so child processes do not inherit them', () => {
    const { api, execArguments } = preloaded([
      '--require',
      PRELOAD,
      `--import=${OWN_URL}`,
      '--import',
      OWN_URL,
      '--title',
      PRELOAD,
      'x.js',
    ]);

    expect([api.before.length, execArguments]).toStrictEqual([1, ['--title', PRELOAD, 'x.js']]);
  });

  it('waits one turn when the runner loads every file in its own process', () => {
    const { api, scheduled } = preloaded(['--test', '--test-isolation=none']);

    expect(api.before).toStrictEqual([]);
    for (const step of scheduled) {
      step();
    }

    expect(api.before.length).toBe(1);
  });

  it('leaves the runner that starts test processes without hooks and with its options', () => {
    const { api, execArguments } = preloaded(['--require', PRELOAD, '--test']);

    expect([api.before, execArguments]).toStrictEqual([[], ['--require', PRELOAD, '--test']]);
  });

  it.each([
    ['a runner that imports it', ['--import', OWN_URL, '--test'], {}],
    ['a test process', ['--require', PRELOAD, '--test'], { NODE_TEST_CONTEXT: 'child' }],
  ])('registers in %s', (_name, execArguments, environment) => {
    expect(preloaded([...execArguments], environment).api.before.length).toBe(1);
  });
});
