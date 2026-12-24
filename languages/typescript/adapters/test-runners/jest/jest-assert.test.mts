import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { watchJestConsole, withFormattedAssert } from './jest-assert.mts';

type BufferedEntry = { readonly message: string; readonly origin: string };
type TestConsole = {
  assert: (...values: readonly unknown[]) => void;
  getBuffer: () => BufferedEntry[] | undefined;
};
type ConsoleClass = new () => TestConsole;

function isConsoleClass(value: unknown): value is ConsoleClass {
  return typeof value === 'function';
}

const jestConsole: unknown = createRequire(import.meta.url)('@jest/console');
const loadedConsole = fieldOf(jestConsole, 'BufferedConsole');
if (!isConsoleClass(loadedConsole)) {
  throw new TypeError('@jest/console exports no BufferedConsole');
}
const BufferedConsole = loadedConsole;

function bufferAfter(consoleClass: ConsoleClass, values: readonly unknown[]): BufferedEntry[] {
  const testConsole = new consoleClass();
  testConsole.assert(...values);
  return testConsole.getBuffer() ?? [];
}

function assertedBy(consoleClass: ConsoleClass, values: readonly unknown[]): string[] {
  return bufferAfter(consoleClass, values).map(({ message }) => message);
}

describe('the Jest console.assert wrapper', () => {
  it('formats a failed assertion with every argument, as Node prints it', () => {
    class Formatted extends BufferedConsole {}
    withFormattedAssert(Formatted);

    expect(assertedBy(Formatted, [false, 'bad %s at %d', 'input', 3])).toEqual([
      'AssertionError [ERR_ASSERTION]: bad input at 3',
    ]);
    expect(assertedBy(Formatted, [undefined, 'bad %s', 'input'])).toEqual([
      'AssertionError [ERR_ASSERTION]: bad input',
    ]);
    expect(assertedBy(BufferedConsole, [false, 'bad %s at %d', 'input', 3])).toEqual([
      'AssertionError [ERR_ASSERTION]: bad %s at %d',
    ]);
  });

  it('leaves a passing assertion, a single message and a message that is no string as Jest has them', () => {
    class Formatted extends BufferedConsole {}
    withFormattedAssert(Formatted);
    const error = new Error('thrown as is');

    expect(assertedBy(Formatted, [true, 'bad %s', { toString: () => 'never formatted' }])).toEqual(
      [],
    );
    expect(assertedBy(Formatted, [false, 'bad %s'])).toEqual([
      'AssertionError [ERR_ASSERTION]: bad %s',
    ]);
    expect(() => assertedBy(Formatted, [false, error, 'more'])).toThrow(error);
    expect(
      assertedBy(Formatted, [false, 'bad %s', { toString: () => assert.fail('no text') }]),
    ).toEqual(['AssertionError [ERR_ASSERTION]: bad %s']);
  });

  it('shows the frame that called console.assert as the origin, as Jest does', () => {
    class Formatted extends BufferedConsole {}
    withFormattedAssert(Formatted);

    const origin = bufferAfter(Formatted, [false, 'bad %s', 'input'])[0]?.origin ?? '';

    const [first] = origin.split('\n');

    expect([origin.includes('jest-assert.mts'), first?.includes('jest-assert.test.mts')]).toEqual([
      false,
      true,
    ]);
  });

  it('wraps the console class of @jest/console when it loads and nothing else', () => {
    class Formatted extends BufferedConsole {}
    class Other extends BufferedConsole {}
    const modules: Record<string, { readonly BufferedConsole: ConsoleClass }> = {
      '@jest/console': { BufferedConsole: Formatted },
      other: { BufferedConsole: Other },
    };
    const moduleClass = { _load: (request: string) => modules[request] };
    watchJestConsole(moduleClass);

    expect(moduleClass._load('other')).toBe(modules['other']);
    expect(moduleClass._load('@jest/console')).toBe(modules['@jest/console']);
    const wrapped = Formatted.prototype.assert;
    moduleClass._load('@jest/console');

    expect(Formatted.prototype.assert).toBe(wrapped);
    expect(Object.hasOwn(Other.prototype, 'assert')).toBe(false);
    expect(assertedBy(Formatted, [false, 'bad %s', 'input'])).toEqual([
      'AssertionError [ERR_ASSERTION]: bad input',
    ]);
  });
});

const FRAME_URL = import.meta.url.replace('.test.mts', '.mts');

function assertedEntry(recorded: unknown, after: readonly unknown[] | undefined): unknown {
  class Recording {
    entries: readonly unknown[] | undefined;
    assert(): void {
      this.entries = after;
    }
    getBuffer(): readonly unknown[] | undefined {
      return this.entries;
    }
  }
  withFormattedAssert(Recording);
  new Recording().assert();
  return recorded;
}

describe('the origin of a buffered assertion', () => {
  it.each([
    ['is no object', 'text'],
    ['is null', JSON.parse('null')],
    ['has no text origin', { origin: 1 }],
    ['starts in another file', { origin: 'at other (/p/other.js:1:1)\nat more' }],
  ])('keeps a last entry that %s', (_name, entry: unknown) => {
    const before = structuredClone(entry);

    expect(assertedEntry(entry, [entry])).toStrictEqual(before);
  });

  it('drops the first frame when it is the wrapper itself, named by URL', () => {
    const entry = { origin: `at formattedAssert (${FRAME_URL}:1:1)\nat caller` };

    expect(assertedEntry(entry, [entry])).toStrictEqual({ origin: 'at caller' });
  });

  it('keeps the entry of an earlier call when the assertion added none', () => {
    const origin = `at formattedAssert (${FRAME_URL}:1:1)\nat caller`;
    const entry = { origin };
    class Full {
      assert(): void {}
      getBuffer(): readonly unknown[] {
        return [entry];
      }
    }
    withFormattedAssert(Full);
    new Full().assert();

    expect(entry).toStrictEqual({ origin });
  });

  it.each([
    ['has no getBuffer', {}],
    ['gives no list from getBuffer', { getBuffer: () => 'nothing' }],
  ])('asserts on a console that %s', (_name, members) => {
    const seen: unknown[] = [];
    class Plain {
      assert(...values: readonly unknown[]): void {
        seen.push(...values);
      }
    }
    withFormattedAssert(Plain);

    Object.assign(new Plain(), members).assert(false, 'bad %s', 'input');

    expect(seen).toStrictEqual([false, 'bad input']);
  });

  it('leaves a class without assert alone', () => {
    const silent = { prototype: {} };
    withFormattedAssert(silent);

    expect(silent.prototype).toStrictEqual({});
  });
});

describe('the loader watch', () => {
  it('does not watch a loader without _load', () => {
    expect(watchJestConsole({})).toStrictEqual({ watching: false });
  });

  it.each([['text'], [JSON.parse('null')], [{ BufferedConsole: 1 }]])(
    'gives back a @jest/console that exports no console class: %j',
    (loaded: unknown) => {
      const moduleClass = { _load: (_request: string) => loaded };

      expect(watchJestConsole(moduleClass)).toStrictEqual({ watching: true });
      expect(moduleClass._load('@jest/console')).toBe(loaded);
    },
  );
});
