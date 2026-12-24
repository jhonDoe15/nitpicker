import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { resolveLayout as untypedResolveLayout } from '../../../layout.mts';
import type { ResolvedLayout } from '../../typed/config-types.mts';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { testHonestyConfigFor } from '../index.mts';
import { setupFilesIn } from '../setup-files.mts';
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
    const config = testHonestyConfigFor(layout, { mockClearingScopes: ['.', 'web'] });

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

describe('stub restores', () => {
  it('ignore concurrency where one project of the config opts out', () => {
    const root = projectWith({
      'vitest.config.ts':
        'export default { test: { sequence: { concurrent: true }, projects: [{ test: { sequence: { concurrent: false } } }] } };',
    });

    expect(stubRestoresIn(root)).toEqual([]);
  });
});
