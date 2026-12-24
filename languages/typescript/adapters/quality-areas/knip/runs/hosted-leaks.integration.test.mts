import { symlinkSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { RUN_ALONE_STATUS } from '../../../../../../shared/processes/run-hosts/run-host-client.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { SPENT_HOST_STATUS } from './scope/process-marks.mts';
import {
  LINTED,
  hostedAndAlone,
  inFolder,
  packageFiles,
  mentioned,
  configNoting,
} from './test-support/hosted-packages.mts';

const tree = scratchTrees('hosted-knip-leaks-');

const TIMEOUT_MS = 60_000;
const KEPT = 0;
const FAILED = 1;

const COMMITLINT = { devDependencies: { '@commitlint/cli': '19.0.0' } };

function lintedPackages(config: string): string {
  return tree({
    ...packageFiles('one', { '.eslintrc.js': config }, LINTED),
    ...packageFiles('two', { '.eslintrc.js': config }, LINTED),
  });
}

describe('what one package leaves behind on a shared host', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it.each([
    [
      'imports',
      'commitlint.config.mjs',
      "import shared from '../shared.mjs';\nexport default shared;\n",
    ],
    ['requires', '.commitlintrc.cjs', "module.exports = require('../shared.mjs').default;\n"],
  ])(
    'evaluates a native ES module again that two configs share when one %s it',
    async (_, file, config) => {
      const root = tree({
        'shared.mjs': [
          "import path from 'node:path';",
          "export default { extends: ['preset-' + path.basename(process.cwd())] };",
          '',
        ].join('\n'),
        ...packageFiles('one', { [file]: config }, COMMITLINT),
        ...packageFiles('two', { [file]: config }, COMMITLINT),
      });
      const { sentBack, statuses, hosted, apart } = await hostedAndAlone(root, ['one', 'two']);
      expect(hosted).toEqual(apart);
      expect(sentBack).toEqual([]);
      expect(statuses).toEqual([SPENT_HOST_STATUS, SPENT_HOST_STATUS]);
      expect(mentioned(hosted[2], /preset-\w+/gu)).toEqual(['preset-two']);
    },
    TIMEOUT_MS,
  );

  it(
    'evaluates a file a repository imports again for a package inside it',
    async () => {
      const config = (file: string): string =>
        `module.exports = import('${file}').then((shared) => shared.default);\n`;
      const root = tree({
        ...packageFiles('repo', { '.eslintrc.js': config('./shared.cjs') }, LINTED),
        'repo/shared.cjs':
          "module.exports = { plugins: [require('node:path').basename(process.cwd())] };\n",
        ...inFolder(
          'repo',
          packageFiles('one', { '.eslintrc.js': config('../shared.cjs') }, LINTED),
        ),
      });
      const { statuses, hosted, apart } = await hostedAndAlone(root, ['repo', 'repo/one']);
      expect(hosted).toEqual(apart);
      expect(statuses).toEqual([SPENT_HOST_STATUS, SPENT_HOST_STATUS]);
    },
    TIMEOUT_MS,
  );

  it(
    'keeps the host after configs that import vitest',
    async () => {
      const files = {
        'vitest.config.ts': [
          "import { defineConfig } from 'vitest/config';",
          "export default defineConfig({ test: { setupFiles: ['./src/setup.ts'] } });",
          '',
        ].join('\n'),
        'src/setup.ts': 'export {};\n',
      };
      const manifest = { devDependencies: { vitest: '4.0.0' } };
      const root = tree({
        ...packageFiles('one', files, manifest),
        ...packageFiles('two', files, manifest),
      });
      symlinkSync(path.resolve('node_modules'), path.join(root, 'node_modules'));
      const { statuses, hosted, apart } = await hostedAndAlone(root, ['one', 'two']);
      expect(hosted).toEqual(apart);
      expect(statuses).toEqual([KEPT, KEPT]);
    },
    TIMEOUT_MS,
  );

  it(
    'remembers every folder a repository read, also after one that was read before',
    async () => {
      const root = tree({
        ...packageFiles('repo', {}, { workspaces: ['one', 'two'] }),
        ...inFolder('repo', packageFiles('one', { 'src/gen.ts': 'export const g = 1;\n' })),
        ...inFolder('repo', packageFiles('two', { 'src/gen.ts': 'export const g = 1;\n' })),
        'repo/.gitignore': 'one/src/gen.ts\ntwo/src/gen.ts\n',
      });
      const folders = ['repo/two', 'repo', 'repo/one'];
      const { statuses, hosted, apart } = await hostedAndAlone(root, folders);
      expect(hosted).toEqual(apart);
      expect(statuses).toEqual([KEPT, RUN_ALONE_STATUS, RUN_ALONE_STATUS]);
    },
    TIMEOUT_MS,
  );

  it(
    'ends the host of a repository that both changed the process and met a folder read before',
    async () => {
      const config = configNoting('globalThis');
      const root = tree({
        ...packageFiles('repo', { '.eslintrc.js': config }, { ...LINTED, workspaces: ['one'] }),
        ...inFolder('repo', packageFiles('one')),
        ...packageFiles('two', { '.eslintrc.js': config }, LINTED),
      });
      const { statuses, hosted, apart } = await hostedAndAlone(root, ['repo/one', 'repo', 'two']);
      expect(hosted).toEqual(apart);
      expect(statuses).toEqual([KEPT, FAILED, SPENT_HOST_STATUS]);
      expect(mentioned(hosted[4], /eslint-plugin-\w+/gu)).toEqual(['eslint-plugin-nothing']);
    },
    TIMEOUT_MS,
  );

  it.each([
    ['a global', 'globalThis'],
    ['a built-in prototype', 'Array.prototype'],
    ['a built-in module', "require('node:os')"],
  ])(
    'ends the host after a config changed %s',
    async (_, owner) => {
      const root = lintedPackages(configNoting(owner));
      const { statuses, hosted, apart } = await hostedAndAlone(root, ['one', 'two']);
      expect(hosted).toEqual(apart);
      expect(statuses).toEqual([SPENT_HOST_STATUS, SPENT_HOST_STATUS]);
    },
    TIMEOUT_MS,
  );

  it(
    'gives a config the arguments of a process of its own',
    async () => {
      const root = lintedPackages(
        [
          "const isKnip = process.argv.some((argument) => argument.includes('knip'));",
          "module.exports = { plugins: [isKnip ? 'under-knip' : 'normal'] };",
          '',
        ].join('\n'),
      );
      const { statuses, hosted, apart } = await hostedAndAlone(root, ['one', 'two']);
      expect(hosted).toEqual(apart);
      expect(statuses).toEqual([KEPT, KEPT]);
    },
    TIMEOUT_MS,
  );
});
