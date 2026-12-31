import { describe, expect, it } from 'vitest';
import { rebaseGlobs, shownConfig } from './jest-coverage.mts';
import { checkedInstrumentApi, hasMeasurableCode } from './runtime-code.mts';

const GLOBS = ['src/**/*.ts', '!src/**/*.spec.*', '!**/dist/**'];

describe('the coverage globs nitpicker gives Jest', () => {
  it('keeps them when Jest runs from the project root', () => {
    expect(rebaseGlobs(GLOBS, { projectRoot: '/p', rootDir: '/p' })).toEqual(GLOBS);
  });

  it('rebases them onto a rootDir inside the project, as the NestJS config sets it', () => {
    expect(rebaseGlobs(GLOBS, { projectRoot: '/p', rootDir: '/p/src' })).toEqual([
      '**/*.ts',
      '../src/**/*.ts',
      '!**/*.spec.*',
      '!../src/**/*.spec.*',
      '!**/dist/**',
      '!../**/dist/**',
    ]);
  });

  it('prefixes them with the project folder when the rootDir is above the project', () => {
    expect(rebaseGlobs(GLOBS, { projectRoot: '/repo/packages/a', rootDir: '/repo' })).toEqual([
      'packages/a/src/**/*.ts',
      '!packages/a/src/**/*.spec.*',
      '!packages/a/**/dist/**',
    ]);
  });

  it('only reaches up for globs that name no file under the rootDir', () => {
    expect(
      rebaseGlobs(['src/**/*.ts', '*/lib/**'], { projectRoot: '/p', rootDir: '/p/test' }),
    ).toEqual(['../src/**/*.ts', 'lib/**', '../*/lib/**']);
  });

  it('drops a glob that names the rootDir itself rather than files in it', () => {
    expect(rebaseGlobs(['src'], { projectRoot: '/p', rootDir: '/p/src' })).toEqual(['../src']);
  });
});

function shown(config: unknown): { status: number; stdout: string; stderr: string } {
  return { status: 0, stdout: `ready\n${JSON.stringify(config, null, '  ')}\n`, stderr: '' };
}

describe('the config Jest prints for --showConfig', () => {
  it('gives the global rootDir, read after any other output', () => {
    const config = { configs: [{ rootDir: '/p/src' }], globalConfig: { rootDir: '/p/src' } };

    expect(shownConfig(shown(config))).toEqual({ rootDir: '/p/src', printsDirectly: false });
  });

  it.each([
    { configs: [{ silent: true }, {}], globalConfig: { rootDir: '/p' } },
    { configs: [{}], globalConfig: { rootDir: '/p', silent: true } },
    { configs: [{}], globalConfig: { rootDir: '/p', verbose: true } },
  ])(
    'prints the console directly when the global config or one project is silent or verbose',
    (config) => {
      expect(shownConfig(shown(config)).printsDirectly).toBe(true);
    },
  );

  it('is an error when Jest printed no global rootDir', () => {
    expect(() => shownConfig(shown({ configs: [], globalConfig: {} }))).toThrow(
      new TypeError('Jest printed a config without a global rootDir for --showConfig'),
    );
  });

  it('is an error when Jest could not load the config', () => {
    const result = { status: 1, stdout: '', stderr: 'Validation Error: rootDir not found' };

    expect(() => shownConfig(result)).toThrow(
      new Error(
        'Jest exited 1 without printing its config for --showConfig\nProcess output:\n' +
          'Validation Error: rootDir not found',
      ),
    );
  });
});

describe('the source files Jest may leave out of its coverage report', () => {
  it.each([
    ['nothing at all', ''],
    ['a comment', '// later\n'],
    ['types', 'export type A = string;\nexport interface B { a: A }\n'],
    ['types after a directive', "'use strict';\nexport type A = 1;\n"],
    ['imported types', "import type { A } from './a';\nexport type B = A[];\n"],
    ['re-exports', "export * from './a';\nexport { b } from './b';\n"],
    ['declarations', 'declare const g: number;\nexport declare function h(): void;\n'],
    ['a variable with no value', 'export let x: number;\n'],
    ['a const enum', 'export const enum E { a }\n'],
    ['a namespace of types', 'export namespace N.M { export interface I { a: 1 } }\n'],
    ['a class with no body to run', 'export class E extends Error {}\n'],
    ['a plain default value', 'export default { a: 1 };\n'],
    ['a declared accessor', 'export declare class K { accessor x: string; }\n'],
    ['an ignored file, which lint reports', '/* istanbul ignore file */\nexport const a = 1;\n'],
  ])('include a file of %s', (_, text) => {
    expect(hasMeasurableCode('a.ts', text)).toBe(false);
  });

  it.each([
    ['a value', 'a.ts', 'export const one = 1;\n'],
    [
      'a function beside types',
      'a.ts',
      'export type A = 1;\nexport function f(): A { return 1; }\n',
    ],
    ['a method', 'a.ts', 'export class K { run(): void {} }\n'],
    ['a decorated class with a field', 'a.ts', '@sealed\nexport class K { a = 1; }\n'],
    ['a type assertion', 'a.ts', 'export const a = <number>b;\n'],
    ['an element', 'a.tsx', 'export const a = <p />;\n'],
    ['a syntax Babel cannot read', 'a.ts', 'export @sealed class K {}\nexport type A =;\n'],
  ])('exclude a file with %s', (_, file, text) => {
    expect(hasMeasurableCode(file, text)).toBe(true);
  });
});

it('refuses a package that is not the Istanbul instrumenter', () => {
  expect(() => checkedInstrumentApi({})).toThrow('The Istanbul instrumenter does not load');
});

it('passes on a failure of the instrumenter that is not about syntax', () => {
  const failing = {
    createInstrumenter: () => ({
      instrumentSync: () => {
        throw new RangeError('too deep');
      },
      lastFileCoverage: () => undefined,
    }),
  };

  expect(() => hasMeasurableCode('a.ts', '', failing)).toThrow('too deep');
});
