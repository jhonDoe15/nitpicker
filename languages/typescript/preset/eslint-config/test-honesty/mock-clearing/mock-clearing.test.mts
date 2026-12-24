import { ESLint } from 'eslint';
import tseslint from 'typescript-eslint';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { resolveLayout as untypedResolveLayout } from '../../../layout.mts';
import { type ResolvedLayout, linterConfigs } from '../../typed/config-types.mts';
import { lintFixture } from '../../../failure-messages/test-support/typed/lint-fixture.mts';
import { testHonestyConfigFor } from '../index.mts';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { mockClearingScopes } from './mock-clearing.mts';

const resolveLayout: () => ResolvedLayout = untypedResolveLayout;
const { projectWith } = useTemporaryProjects('nitpicker-mock-clearing-');
const SHARED_MOCK = [
  "import { expect, it, vi } from 'vitest';",
  'const send = vi.fn();',
  "it('a', () => { notify(send); expect(send).toHaveBeenCalledTimes(1); });",
  "it('b', () => { notify(send); });",
].join('\n');

describe('folders whose runner clears mocks between tests', () => {
  it.each([
    ['no runner config', { 'package.json': '{}' }, []],
    [
      'clearMocks in a Jest config',
      { 'jest.config.js': 'module.exports = { clearMocks: true };' },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'clearMocks set to false',
      { 'jest.config.js': 'module.exports = { clearMocks: false, restoreMocks: false };' },
      [],
    ],
    [
      'a script that names clearAllMocks outside the jest key',
      { 'package.json': JSON.stringify({ scripts: { clearAllMocks: 'x' }, jest: {} }) },
      [],
    ],
    [
      'mockReset in a package Vitest config',
      { 'packages/web/vitest.config.ts': 'export default { test: { mockReset: true } };' },
      [{ scope: 'packages/web', clearing: 'clears' }],
    ],
    [
      'clearAllMocks in a setup file the config names',
      {
        'vitest.config.mts': "export default { test: { setupFiles: ['./test/setup.ts'] } };",
        'test/setup.ts': 'afterEach(() => { vi.clearAllMocks(); });',
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'an extensionless setup file that imports the file that clears',
      {
        'vitest.config.ts': "export default { test: { setupFiles: ['./test/setup'] } };",
        'test/setup.ts': "import './clear';",
        'test/clear.ts': 'afterEach(() => { for (const each of mocks) each.mockClear(); });',
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'a base config behind a project alias',
      { 'vitest.config.ts': "import base from '@/vitest.shared';\nexport default base;" },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'a Jest setup file named with <rootDir>',
      {
        'jest.config.js': "module.exports = { setupFilesAfterEnv: ['<rootDir>/setup.js'] };",
        'setup.js': 'beforeEach(() => jest.resetAllMocks());',
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'resetMocks in the jest key of package.json',
      { 'package.json': JSON.stringify({ jest: { resetMocks: true } }) },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'react-scripts, which resets mocks by default',
      { 'app/package.json': JSON.stringify({ devDependencies: { 'react-scripts': '5.0.1' } }) },
      [{ scope: 'app', clearing: 'clears' }],
    ],
    [
      'restoreMocks in a Vitest config',
      { 'vitest.config.ts': 'export default { test: { restoreMocks: true } };' },
      [{ scope: '.', clearing: 'restores' }],
    ],
    [
      'restoreAllMocks in a setup file',
      {
        'vitest.config.ts': "export default { test: { setupFiles: ['./setup.ts'] } };",
        'setup.ts': 'afterEach(() => { vi.restoreAllMocks(); });',
      },
      [{ scope: '.', clearing: 'restores' }],
    ],
    [
      'clearMocks beside restoreMocks',
      { 'jest.config.js': 'module.exports = { restoreMocks: true, clearMocks: true };' },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'restoreMocks in the jest key of package.json',
      { 'package.json': JSON.stringify({ jest: { restoreMocks: true } }) },
      [{ scope: '.', clearing: 'restores' }],
    ],
    [
      'a shared config that cannot be read',
      { 'jest.config.js': "module.exports = { ...require('@acme/jest-config') };" },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'an unknown preset',
      { 'jest.config.js': "module.exports = { preset: '@acme/jest-preset' };" },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'tooling imports and ts-jest only',
      {
        'vitest.config.ts':
          "import react from '@vitejs/plugin-react';\nimport { defineConfig } from 'vitest/config';\nexport default defineConfig({ plugins: [react()] });",
        'jest.config.js': "module.exports = { preset: 'ts-jest' };",
      },
      [],
    ],
  ])('finds %s', (_name, files, expected) => {
    expect(mockClearingScopes(projectWith(files))).toEqual(expected);
  });

  it('turn the shared mock check off in those folders only', () => {
    const layout = resolveLayout();
    const config = linterConfigs([
      { languageOptions: { parser: tseslint.parser } },
      ...testHonestyConfigFor(layout, {
        mockClearingScopes: [{ scope: 'test/web', clearing: 'clears' }],
      }),
    ]);
    const ruleIds = (filename: string) =>
      lintFixture({ config, filename, code: SHARED_MOCK }).map(({ ruleId }) => ruleId);

    expect(ruleIds('test/a.test.ts')).toEqual(['nitpicker/no-uncleared-shared-mock']);
    expect(ruleIds('test/web/a.test.ts')).toEqual([]);
  });

  it.each([
    ['test/a.test.ts', [2, { restoresAll: true }]],
    ['test/api/a.test.ts', [2, { restoresAll: true }]],
    ['test/web/a.test.ts', [0, { restoresAll: true }]],
    ['src/api/a.ts', undefined],
    ['scripts/a.ts', undefined],
  ])('sets the shared mock rule for %s', async (file, expected) => {
    const eslint = new ESLint({
      overrideConfigFile: true,
      overrideConfig: linterConfigs([
        { files: ['**/*.ts'] },
        ...testHonestyConfigFor(resolveLayout(), {
          mockClearingScopes: [
            { scope: '.', clearing: 'restores' },
            { scope: 'test/api', clearing: 'restores' },
            { scope: 'test/web', clearing: 'clears' },
          ],
        }),
      ]),
    });
    const config: unknown = await eslint.calculateConfigForFile(file);

    expect(fieldOf(fieldOf(config, 'rules'), 'nitpicker/no-uncleared-shared-mock')).toEqual(
      expected,
    );
  });
});
