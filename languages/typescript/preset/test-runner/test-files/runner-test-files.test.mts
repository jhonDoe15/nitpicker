import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { LayoutTestFiles } from '../../layout/layout-types.mts';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import {
  loadedMochaOptions,
  mochaLoadArguments,
  mochaModulePath,
  mochaMutationOptions,
  noSourceOptions,
  projectMocha,
} from './mocha-options.mts';
import { nodeScriptPatterns, runnerTestFileFacts, runnerTestFiles } from './runner-test-files.mts';
import { VITEST_TEST_FILES, defaultTestFiles } from './test-file-patterns.mts';

const roots: string[] = [];
const JEST_DEFAULT_MATCH = [
  '**/__tests__/**/*.?([mc])[jt]s?(x)',
  '**/?(*.)+(spec|test).?([mc])[jt]s?(x)',
];

afterAll(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

type ProjectFiles = Readonly<Record<string, string | object>>;

function projectWith(files: ProjectFiles): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-runner-test-files-'));
  roots.push(root);
  symlinkSync(path.join(PACKAGE_ROOT, 'node_modules'), path.join(root, 'node_modules'), 'dir');
  for (const [name, text] of Object.entries(files)) {
    const file = path.join(root, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, typeof text === 'string' ? text : JSON.stringify(text));
  }
  return root;
}

function patterns({
  include = [],
  exclude = [],
  includeRegexes = [],
  excludeRegexes = [],
}: Partial<LayoutTestFiles>): LayoutTestFiles {
  return { include, exclude, includeRegexes, excludeRegexes };
}

function testFilesOf(files: ProjectFiles, configured?: string): LayoutTestFiles {
  return runnerTestFiles(projectWith(files), { configured });
}

describe('the node:test script patterns', () => {
  it('keeps the positional patterns and skips option values', () => {
    expect(
      nodeScriptPatterns([
        '--test-name-pattern',
        'parse',
        '--import',
        './setup.mjs',
        '--test-reporter=spec',
        'test/**/*.mjs',
        'checks/*.js',
      ]),
    ).toEqual(['test/**/*.mjs', 'checks/*.js']);
  });

  it('skips the value of every valued test option', () => {
    expect(
      nodeScriptPatterns([
        '--test-global-setup',
        'setup/global.mjs',
        '--test-isolation',
        'none',
        '--test-shard',
        '1/2',
        '--test-concurrency',
        '2',
        '--test-coverage-include',
        'src/**',
        '--experimental-test-isolation',
        'process',
        '--env-file',
        '.env.test',
        'checks/**/*.test.js',
      ]),
    ).toEqual(['checks/**/*.test.js']);
  });

  it('falls back to the node:test default patterns without a positional one', () => {
    expect(testFilesOf({ 'package.json': { scripts: { test: 'node --test' } } })).toEqual(
      defaultTestFiles('node'),
    );
  });
});

describe('the Mocha spec', () => {
  it('reads the spec and ignore of the .mocharc file', () => {
    const files = {
      'package.json': { scripts: { test: 'mocha' } },
      '.mocharc.json': { spec: ['./spec/**/*.spec.js'], ignore: ['spec/slow/**'] },
    };

    expect(testFilesOf(files)).toEqual(
      patterns({ include: ['spec/**/*.spec.js'], exclude: ['spec/slow/**'] }),
    );
  });

  it('expands a spec folder by the extensions, recursively when the script says so', () => {
    const files = {
      'package.json': { scripts: { test: 'mocha --recursive --extension ts checks' } },
      'checks/a.ts': '',
    };

    expect(testFilesOf(files)).toEqual(patterns({ include: ['checks/**/*.ts'] }));
  });

  it('defaults to the test folder, and adds the extensions to a spec that names no file', () => {
    expect(
      testFilesOf({ 'package.json': { scripts: { test: 'mocha' } }, 'test/a.js': '' }),
    ).toEqual(patterns({ include: ['test/*.{js,cjs,mjs}'] }));
    expect(testFilesOf({ 'package.json': { scripts: { test: 'mocha test/main' } } })).toEqual(
      patterns({ include: ['test/main.{js,cjs,mjs}'] }),
    );
  });
});

describe('the Jest test files', () => {
  it('reads testMatch and testPathIgnorePatterns from the config the script names', () => {
    const files = {
      'package.json': { scripts: { test: 'jest -c config/jest.config.cjs' } },
      'config/jest.config.cjs': [
        'module.exports = {',
        "  rootDir: '..',",
        "  testMatch: ['<rootDir>/checks/**/*.js', '!**/fixtures/**'],",
        "  testPathIgnorePatterns: ['<rootDir>/checks/slow/'],",
        '};',
        '',
      ].join('\n'),
    };

    expect(testFilesOf(files)).toEqual(
      patterns({
        include: ['checks/**/*.js'],
        exclude: ['**/fixtures/**'],
        excludeRegexes: ['^/checks/slow/'],
      }),
    );
  });

  it('anchors an ignore pattern that starts at the rootDir, with or without a caret', () => {
    const files = {
      'package.json': {
        scripts: { test: 'jest' },
        jest: { testPathIgnorePatterns: ['^<rootDir>/build/', '<rootDir>/dist/'] },
      },
    };

    expect(testFilesOf(files)).toEqual(
      patterns({ include: JEST_DEFAULT_MATCH, excludeRegexes: ['^/build/', '^/dist/'] }),
    );
  });

  it('keeps the matches under the roots of the project', () => {
    const files = {
      'package.json': {
        scripts: { test: 'jest' },
        jest: { roots: ['<rootDir>/test'], testMatch: ['**/*.ts'] },
      },
      'test/a.ts': '',
    };

    expect(testFilesOf(files)).toEqual(
      patterns({ include: ['test/**/*.ts'], excludeRegexes: ['/node_modules/'] }),
    );
  });

  it('leaves out a project whose runner lints or type-checks instead of running tests', () => {
    const files = {
      'package.json': { scripts: { test: 'jest' } },
      'lint-runner.js': 'module.exports = class LintRunner { async runTests() {} };\n',
      'jest.config.cjs': [
        'module.exports = {',
        '  projects: [',
        "    { runner: '<rootDir>/lint-runner.js', testMatch: ['<rootDir>/src/**/*.js'] },",
        "    { testMatch: ['<rootDir>/test/**/*.test.js'] },",
        '  ],',
        '};',
        '',
      ].join('\n'),
    };

    expect(testFilesOf(files)).toEqual(
      patterns({ include: ['test/**/*.test.js'], excludeRegexes: ['/node_modules/'] }),
    );
  });

  it('reads testRegex', () => {
    const files = {
      'package.json': {
        scripts: { test: 'jest' },
        jest: { testRegex: String.raw`/specs/.*\.js$` },
      },
    };

    expect(testFilesOf(files)).toEqual(
      patterns({
        includeRegexes: [String.raw`/specs/.*\.js$`],
        excludeRegexes: ['/node_modules/'],
      }),
    );
  });
});

describe('the Vitest test files', () => {
  it("adds the project config's include and exclude to the nitpicker naming", () => {
    const files = {
      'package.json': { scripts: { test: 'vitest run' } },
      'vitest.config.mjs': [
        'export default {',
        "  test: { include: ['checks/**/*.check.ts'], exclude: ['checks/slow/**'] },",
        '};',
        '',
      ].join('\n'),
    };

    expect(testFilesOf(files)).toEqual(
      patterns({
        include: [...VITEST_TEST_FILES, 'checks/**/*.check.ts'],
        exclude: ['checks/slow/**'],
      }),
    );
  });

  it('follows the configured runner over the detected one', () => {
    expect(testFilesOf({ 'package.json': { scripts: { test: 'vitest' } } }, 'mocha')).toEqual(
      patterns({ include: ['test/*.{js,cjs,mjs}'] }),
    );
  });
});

describe('a project config the test files cannot be read from', () => {
  const BROKEN = "throw new Error('broken config');\n";
  const cases = [
    {
      runner: 'jest',
      files: { 'package.json': { scripts: { test: 'jest' } }, 'jest.config.cjs': BROKEN },
      notice: /^The Jest config could not be read \([\s\S]*broken config[\s\S]*\), so nitpicker/u,
    },
    {
      runner: 'vitest',
      files: { 'package.json': { scripts: { test: 'vitest' } }, 'vitest.config.mjs': BROKEN },
      notice: /^The Vitest config vitest\.config\.mjs could not be read \([\s\S]*broken config/u,
    },
    {
      runner: 'mocha',
      files: { 'package.json': { scripts: { test: 'mocha' } }, '.mocharc.cjs': BROKEN },
      notice: /^The Mocha options could not be read \([\s\S]*broken config[\s\S]*\), so nitpicker/u,
    },
  ];

  it.each(cases)('carries the $runner read failure into a notice', ({ runner, files, notice }) => {
    expect(runnerTestFileFacts(projectWith(files), {})).toEqual({
      testFiles: defaultTestFiles(runner),
      domEnvironment: false,
      notices: [expect.stringMatching(notice)],
    });
  });

  it('loads a .mocharc.cjs in a child process, never in the nitpicker process', () => {
    const files = {
      'package.json': { scripts: { test: 'mocha' } },
      '.mocharc.cjs':
        "globalThis.loadedMocharc = true;\nmodule.exports = { spec: 'checks/*.js' };\n",
    };

    expect(testFilesOf(files)).toEqual(patterns({ include: ['checks/*.js'] }));
    expect(Object.hasOwn(globalThis, 'loadedMocharc')).toBe(false);
  });
});

const FAKE_OPTIONS = { _: ['a.js'], 'async-only': false };

function fakeMochaProject(files: ProjectFiles): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-fake-mocha-'));
  roots.push(root);
  const all = {
    'node_modules/mocha/package.json': { name: 'mocha', version: '12.0.0' },
    'node_modules/mocha/lib/cli/options.cjs': `exports.loadOptions = () => (${JSON.stringify(FAKE_OPTIONS)});`,
    'node_modules/mocha/lib/cli/node-flags.cjs':
      'exports.isNodeFlag = () => false; exports.unparseNodeFlags = () => [];',
    ...files,
  };
  for (const [name, text] of Object.entries(all)) {
    const file = path.join(root, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, typeof text === 'string' ? text : JSON.stringify(text));
  }
  return root;
}

describe('the Mocha options read for mutation testing', () => {
  const MOCHARC = {
    recursive: true,
    extension: ['ts'],
    ui: 'tdd',
    'async-only': true,
    'v8-stack-trace-limit': 5,
    require: ['setup.js'],
  };

  it('turns the options of the .mocharc file into Stryker options and node flags', () => {
    const root = projectWith({ 'package.json': {}, '.mocharc.json': MOCHARC, 'test/a.ts': '' });

    expect(mochaMutationOptions({ projectRoot: root, tokens: [], testFiles: [] })).toEqual({
      mochaOptions: {
        'no-config': true,
        'no-package': true,
        require: ['setup.js'],
        extension: ['ts'],
        ui: 'tdd',
        'async-only': true,
        spec: ['test/**/*.ts'],
      },
      nodeArguments: ['--stack-trace-limit=5'],
    });
  });

  it('expands the folders among the test files by every extension and keeps the rest', () => {
    const root = projectWith({
      'package.json': {},
      '.mocharc.json': { recursive: true, extension: ['ts', 'js'] },
      'test/a.ts': '',
    });

    const { mochaOptions } = mochaMutationOptions({
      projectRoot: root,
      tokens: [],
      testFiles: ['../outside', 'missing', 'test/'],
    });

    expect(mochaOptions['spec']).toEqual(['../outside', 'missing', 'test/**/*.{ts,js}']);
  });

  it('reads the options with the Mocha of the live project when the base has none', () => {
    const base = projectWith({ 'package.json': {}, '.mocharc.json': { ui: 'tdd' } });
    const live = projectWith({ 'package.json': {} });
    const noMocha = mkdtempSync(path.join(tmpdir(), 'nitpicker-no-mocha-'));
    roots.push(noMocha);
    const request = { projectRoot: noMocha, tokens: [] };

    expect(
      fieldOf(loadedMochaOptions({ ...request, projectRoot: base, liveProjectRoot: live }), 'ui'),
    ).toBe('tdd');
    expect(fieldOf(loadedMochaOptions({ ...request, projectRoot: live }), 'ui')).toBe('bdd');
    expect(loadedMochaOptions({ ...request, liveProjectRoot: fakeMochaProject({}) })).toEqual(
      FAKE_OPTIONS,
    );
    expect(loadedMochaOptions(request)).toBe(undefined);
  });

  it('leaves out the options a Mocha does not report', () => {
    const root = fakeMochaProject({ 'package.json': {} });

    expect(mochaMutationOptions({ projectRoot: root, tokens: [], testFiles: ['b.js'] })).toEqual({
      mochaOptions: { 'no-config': true, 'no-package': true, spec: ['a.js', 'b.js'] },
      nodeArguments: [],
    });
  });

  it('refuses to mutate the tests of a project without Mocha', () => {
    const root = projectWith({ 'package.json': {} });
    rmSync(path.join(root, 'node_modules'));

    expect(() => mochaMutationOptions({ projectRoot: root, tokens: [], testFiles: [] })).toThrow(
      `Mocha is not installed in ${root}, so its tests cannot be mutated.`,
    );
  });

  it('finds the installed Mocha also from a project root that ends with a separator', () => {
    const root = projectWith({ 'package.json': {} });

    expect(projectMocha(`${root}${path.sep}`)?.major).toBe(projectMocha(root)?.major);
    expect(projectMocha(root)?.root).toBe(path.join(PACKAGE_ROOT, 'node_modules', 'mocha'));
  });

  it('fails on a Mocha whose package.json cannot be read', () => {
    const root = fakeMochaProject({ 'package.json': {} });
    writeFileSync(path.join(root, 'node_modules/mocha/package.json'), '{ broken');

    expect(() => projectMocha(root)).toThrow(`Could not read the Mocha installed for ${root}`);
  });

  it('names the .cjs Mocha module, or the .js one of an older Mocha, inside the package only', () => {
    const modern = projectWith({ 'package.json': {} });
    const old = mkdtempSync(path.join(tmpdir(), 'nitpicker-old-mocha-'));
    roots.push(old);
    const mocha = projectMocha(modern);
    const root = old;

    expect(path.basename(mochaModulePath({ root: mocha?.root ?? '' }, 'options'))).toBe(
      'options.cjs',
    );
    expect(mochaModulePath({ root }, 'options')).toBe(path.join(root, 'lib', 'cli', 'options.js'));
    expect(() => mochaModulePath({ root }, '../../../outside')).toThrow(
      'Mocha module ../../../outside is outside the Mocha package',
    );
  });

  it('fails on a Mocha module that lacks the function it needs', () => {
    const root = fakeMochaProject({
      'package.json': {},
      'node_modules/mocha/lib/cli/options.cjs': 'module.exports = {};\n',
    });

    expect(() => mochaMutationOptions({ projectRoot: root, tokens: [], testFiles: [] })).toThrow(
      new TypeError('The Mocha module has no loadOptions function'),
    );
  });
});

describe('the Mocha sources of a project without any', () => {
  it('turns them off under Node.js and names an empty one under Deno', () => {
    const root = projectWith({});
    const [option, empty = '', ...rest] = mochaLoadArguments(root, [], { deno: '2.9.6' });

    expect(mochaLoadArguments(root, [], {})).toEqual(['--no-config', '--no-package']);
    expect([option, ...rest]).toEqual(['--config', '--package', empty]);
    expect(JSON.parse(readFileSync(empty, 'utf8'))).toEqual({});
    expect(noSourceOptions({})).toEqual({ 'no-config': true, 'no-package': true });
    expect(noSourceOptions({ deno: '2.9.6' })).toEqual({ config: empty, package: empty });
    expect(mochaLoadArguments(root, ['--no-config', '--no-package'], { deno: '2.9.6' })).toEqual([
      '--config',
      empty,
      '--package',
      empty,
    ]);
  });
});
