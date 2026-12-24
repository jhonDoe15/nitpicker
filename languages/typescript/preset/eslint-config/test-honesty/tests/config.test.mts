import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { resolveLayout as untypedResolveLayout } from '../../../layout.mts';
import type { ResolvedLayout } from '../../typed/config-types.mts';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { testHonestyConfigFor } from '../index.mts';
import { setupFilesBesideTestsIn, setupFilesIn } from '../setup-files.mts';
import { stubRestoresIn } from '../stub-restores.mts';

const resolveLayout: () => ResolvedLayout = untypedResolveLayout;
const layout = resolveLayout();
const { projectWith } = useTemporaryProjects('nitpicker-test-honesty-');

const matcherRulesOf = (runner: string) =>
  Object.keys(testHonestyConfigFor(layout, { runner })[0]?.rules ?? {}).filter((id) =>
    id.startsWith(`${runner}/`),
  );

describe('the test honesty config', () => {
  it('adds matcher rules only for runners that have a matcher plugin', () => {
    const matchers = (runner: string) =>
      matcherRulesOf(runner).filter((id) => id.endsWith('/prefer-called-with'));

    expect([matchers('vitest'), matcherRulesOf('node')]).toEqual([
      ['vitest/prefer-called-with'],
      [],
    ]);
  });

  it('checks unit tests of a layout without runner source test globs', () => {
    const plain = { ...layout };
    Reflect.deleteProperty(plain, 'runnerSourceTestGlobs');

    expect(testHonestyConfigFor(plain)[1]?.files).toEqual(testHonestyConfigFor(layout)[1]?.files);
  });

  it('turns the shared mock rule off in the whole project or in one folder', () => {
    const config = testHonestyConfigFor(layout, {
      mockClearingScopes: [
        { scope: '.', clearing: 'clears' },
        { scope: 'web', clearing: 'clears' },
        { scope: 'api', clearing: 'restores' },
      ],
    });

    expect(config.at(-1)?.files).toEqual([
      expect.stringMatching(/^\*\*\/\*\./u),
      expect.stringMatching(/^web\/\*\*\/\*\./u),
    ]);
  });
});

describe('setup files of a project', () => {
  it.each([
    [
      'a Jest project glob over a missing folder',
      { 'jest.config.js': "module.exports = { projects: ['<rootDir>/packages/*'] };" },
      'jest',
    ],
    ['a manifest that is not JSON', { 'package.json': '{' }, 'mocha'],
    ['a runner it does not know', { 'vitest.config.ts': 'export default {};' }, 'ava'],
  ])('are none for %s', (_case, files, runner) => {
    expect(setupFilesIn(projectWith(files), runner)).toEqual([]);
  });

  it('fails loudly when the manifest cannot be read', () => {
    const root = projectWith({});
    mkdirSync(path.join(root, 'package.json'));

    expect(() => setupFilesIn(root, 'node')).toThrow('EISDIR');
  });
});

function testScript(test: string) {
  return { 'package.json': JSON.stringify({ scripts: { test } }) };
}

describe('setup files whose code counts as covered by the tests', () => {
  it.each([
    [
      'Vitest setup files, not its global setup',
      'vitest',
      {
        'vitest.config.ts':
          "export default { test: { setupFiles: ['./a.ts'], globalSetup: ['./b.ts'] } };",
      },
      ['a.ts'],
    ],
    [
      'a Vitest file that is both',
      'vitest',
      {
        'vitest.config.ts':
          "export default { test: { setupFiles: './a.ts', globalSetup: './a.ts' } };",
      },
      ['a.ts'],
    ],
    [
      'Jest setup files, not its global setup and teardown',
      'jest',
      {
        'jest.config.js':
          "module.exports = { globalSetup: './a.js', globalTeardown: './b.js', setupFiles: ['./c.js'], setupFilesAfterEnv: ['./d.js'] };",
      },
      ['c.js', 'd.js'],
    ],
    [
      'Mocha required files',
      'mocha',
      testScript('mocha --require ./a.cjs --file ./b.js'),
      ['a.cjs', 'b.js'],
    ],
    [
      'Node preloads, not a global setup in its own process',
      'node',
      testScript('node --import ./a.mjs --test-global-setup=./b.mjs --test'),
      ['a.mjs'],
    ],
    [
      'a Node global setup in the process of the tests',
      'node',
      testScript('node --test --test-isolation=none --test-global-setup ./b.mjs'),
      ['b.mjs'],
    ],
    [
      'a Node global setup with the older isolation option',
      'node',
      testScript(`node --test --experimental-test-isolation='none' --test-global-setup ./b.mjs`),
      ['b.mjs'],
    ],
    [
      'a Node global setup of a file run without the test runner',
      'node',
      testScript('node --test-global-setup ./b.mjs run.test.mjs'),
      ['b.mjs'],
    ],
  ])('are %s', (_case, runner, files, expected) => {
    expect(setupFilesBesideTestsIn(projectWith(files), runner)).toEqual(expected);
  });

  it('are the only ones that may not import production code', () => {
    const config = testHonestyConfigFor(layout, {
      setupFiles: ['a.ts', 'b.ts'],
      setupFilesBesideTests: ['a.ts'],
    });
    const filesOf = (rule: string) =>
      config.filter(({ rules }) => rules?.[rule] !== undefined).at(-1)?.files;

    expect([
      filesOf('nitpicker/no-production-imports-in-setup-files'),
      filesOf('nitpicker/no-inherited-git-environment'),
    ]).toEqual([['a.ts'], ['a.ts', 'b.ts']]);
  });
});

describe('stub restores', () => {
  it('ignore concurrency where one project of the config opts out', () => {
    const root = projectWith({
      'vitest.config.ts':
        'export default { test: { sequence: { concurrent: true }, projects: [{ test: { sequence: { concurrent: false } } }] } };',
    });

    expect(stubRestoresIn(root)).toEqual([]);
  });
});
