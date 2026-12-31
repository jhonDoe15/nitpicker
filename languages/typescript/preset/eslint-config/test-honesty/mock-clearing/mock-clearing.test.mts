import { ESLint } from 'eslint';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { lintFixture } from '../../../failure-messages/test-support/harness.mts';
import { policyPart } from '../../../test-support/policy-part.mts';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { mockClearingScopes } from './mock-clearing.mts';
import { runnerReferences } from './runner-references.mts';

const { projectWith } = useTemporaryProjects('nitpicker-mock-clearing-');
const CLEARS = 'export default { test: { clearMocks: true } };';
const RESTORES = 'export default { test: { restoreMocks: true } };';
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
      'nothing behind a folder that only an alias or a test folder names',
      {
        'vitest.config.ts':
          "const alias = { '~': './src' };\nexport default { resolve: { alias: { '@': './src' } }, test: { dir: './src' } };",
        'src/index.ts': 'export const reset = (send) => send.mockClear();',
      },
      [],
    ],
    [
      'nothing behind the sources of an inline project',
      {
        'vitest.config.ts':
          "export default { test: { projects: [{ test: { include: ['./src/a.ts'] } }] } };",
        'src/a.ts': 'export const reset = (send) => send.mockClear();',
      },
      [],
    ],
    [
      'a setup file that a shared module lists',
      {
        'vitest.config.ts':
          "import { files } from './shared';\nexport default { test: { setupFiles: files } };",
        'shared.ts': "export const files = ['./clear.ts'];",
        'clear.ts': 'afterEach(() => { vi.clearAllMocks(); });',
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'a custom test environment that clears',
      {
        'jest.config.json': '{ "testEnvironment": "./env.js" }',
        'env.js': 'this.moduleMocker.clearAllMocks();',
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'a config that a workspace list names',
      {
        'vitest.workspace.ts': "export default ['./unit.ts'] satisfies string[];",
        'unit.ts': CLEARS,
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'a config that a JSON workspace names',
      { 'vitest.workspace.json': '["./unit.ts"]', 'unit.ts': CLEARS },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'a setup file after an empty string and an apostrophe',
      {
        'vitest.config.ts':
          "export default { define: { BASE: '' }, test: { name: \"team's\", setupFiles: './clear.ts' } };",
        'clear.ts': 'afterEach(() => { vi.clearAllMocks(); });',
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'a file required after a regular expression with a backtick',
      {
        'jest.config.js': "const re = /`/;\nrequire('./jest.hooks');\nmodule.exports = {};",
        'jest.hooks.js': 'beforeEach(() => jest.clearAllMocks());',
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    ['nothing for a setup file that is missing', { 'vitest.config.ts': "setup('./gone.ts');" }, []],
    [
      'nothing four files away from the config',
      {
        'vitest.config.ts': "import './a';",
        'a.ts': "import './b';",
        'b.ts': "import './c';",
        'c.ts': "import './d';",
        'd.ts': 'mock.mockClear();',
      },
      [],
    ],
    [
      'only restoring where an imported package.json names sources that clear',
      {
        'vitest.config.ts':
          "import manifest from './package.json';\nexport default { test: { name: manifest.name, restoreMocks: true } };",
        'package.json': JSON.stringify({ name: 'a', exports: './src/index.ts' }),
        'src/index.ts': 'export const reset = (send) => send.mockClear();',
      },
      [{ scope: '.', clearing: 'restores' }],
    ],
    [
      'a setup file under the jest key of a required package.json',
      {
        'jest.config.js': "module.exports = require('./package.json').jest;",
        'package.json': JSON.stringify({ jest: { setupFiles: ['./clear.js'] } }),
        'clear.js': 'beforeEach(() => jest.clearAllMocks());',
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'nothing in comments',
      {
        'vitest.config.ts':
          "// clearMocks: true\n/* import base from '@/vitest.shared'; */\nimport './setup';\nexport default {};",
        'setup.ts': '/** Restore it with `mockRestore()` or `restoreAllMocks()`. */\nexport {};',
      },
      [],
    ],
    [
      'a call after a string that opens a comment',
      {
        'vitest.config.ts': "import './setup';",
        'setup.ts': "const files = ' /*';\nafterEach(() => vi.clearAllMocks()); // */",
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'nothing behind a commented require or import',
      {
        'vitest.config.ts':
          "/** e.g. require('./clear') */\n// import x from './clear'\nexport default {};",
        'clear.ts': 'afterEach(() => vi.clearAllMocks());',
      },
      [],
    ],
    [
      'a call at the end of a very long chain',
      {
        'vitest.config.ts': "import './setup';",
        'setup.ts': `'x'${'.at(0)'.repeat(2000)}; // chained\nafterEach(() => vi.clearAllMocks());`,
      },
      [{ scope: '.', clearing: 'clears' }],
    ],
    [
      'nothing through an imported package.json that is not an object',
      {
        'vitest.config.ts': "import './package.json';",
        'package.json': '["./clear.js"]',
        'clear.js': 'mock.mockClear();',
      },
      [],
    ],
    [
      'a call after markup text that looks like a comment',
      {
        'vitest.config.ts': "import './setup';",
        'setup.tsx': 'const a = <p>/*</p>;\nafterEach(() => vi.clearAllMocks());',
      },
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

  it('reads nothing from a file that is gone', () => {
    const file = `${projectWith({})}/gone.ts`;

    const { code, ...read } = runnerReferences(file);

    expect(read).toEqual({ text: '', specifiers: [], paths: [] });
    expect(code()).toBe('');
  });

  it('turn the shared mock check off in those folders only', async () => {
    const files = { 'test/web/vitest.config.ts': CLEARS };
    const config = await policyPart(['test-honesty'], { files });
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
    const files = {
      'vitest.config.ts': RESTORES,
      'test/api/vitest.config.ts': RESTORES,
      'test/web/vitest.config.ts': CLEARS,
    };
    const eslint = new ESLint({
      overrideConfigFile: true,
      overrideConfig: [{ files: ['**/*.ts'] }, ...(await policyPart(['test-honesty'], { files }))],
    });
    const config: unknown = await eslint.calculateConfigForFile(file);

    expect(fieldOf(fieldOf(config, 'rules'), 'nitpicker/no-uncleared-shared-mock')).toEqual(
      expected,
    );
  });
});
