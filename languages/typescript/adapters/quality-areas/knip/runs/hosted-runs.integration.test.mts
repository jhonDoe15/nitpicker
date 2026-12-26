import { afterEach, describe, expect, it, vi } from 'vitest';
import { RUN_ALONE_STATUS } from '../../../../../../shared/processes/run-hosts/run-host-client.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import {
  LINTED,
  hostedAndAlone,
  inFolder,
  mentioned,
  packageFiles,
} from './test-support/hosted-packages.mts';

const tree = scratchTrees('hosted-knip-');

const TIMEOUT_MS = 60_000;
const KEPT = 0;
const FAILED = 1;
const EXITED = 0;

describe('knip on the shared hosts of a run', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it(
    'loads what a config shares with the last package again',
    async () => {
      const root = tree({
        'shared.cjs':
          "module.exports = { plugins: [require('node:path').basename(process.cwd())] };\n",
        ...packageFiles(
          'one',
          { '.eslintrc.js': "module.exports = require('../shared.cjs');\n" },
          LINTED,
        ),
        ...packageFiles(
          'two',
          { '.eslintrc.js': "module.exports = require('../shared.cjs');\n" },
          LINTED,
        ),
      });
      const { sentBack, statuses, hosted, apart } = await hostedAndAlone(root, ['one', 'two']);
      expect(hosted).toEqual(apart);
      expect(sentBack).toEqual([]);
      expect(statuses).toEqual([KEPT, KEPT]);
      expect(mentioned(hosted[2], /eslint-plugin-\w+/gu)).toEqual(['eslint-plugin-two']);
    },
    TIMEOUT_MS,
  );

  it(
    "reads each package's own tsconfig paths, ignore file and manifest key",
    async () => {
      const own = (name: string): Record<string, string> => ({
        '../tsconfig.json': JSON.stringify({
          compilerOptions: {
            lib: ['ES2022'],
            types: [],
            paths: { '#preset': [`./${name}/config/${name}.ts`] },
          },
        }),
        [`config/${name}.ts`]: `export default { extends: ['preset-${name}'] };\n`,
        'commitlint.config.ts': "import preset from '#preset';\nexport default preset;\n",
        '.gitignore': `ignored-${name}.ts\n`,
        'src/ignored-one.ts': 'export const a = 1;\n',
        'src/ignored-two.ts': 'export const b = 1;\n',
      });
      const manifest = {
        devDependencies: { '@commitlint/cli': '19.0.0' },
        knip: { ignore: ['src/**'] },
      };
      const root = tree({
        ...inFolder('left', packageFiles('one', own('one'), manifest)),
        ...inFolder('right', packageFiles('two', own('two'), manifest)),
      });
      const { sentBack, statuses, hosted, apart } = await hostedAndAlone(root, [
        'left/one',
        'right/two',
      ]);
      expect(hosted).toEqual(apart);
      expect(sentBack).toEqual([]);
      expect(statuses).toEqual([KEPT, KEPT]);
      expect(mentioned(hosted[2], /preset-\w+/gu)).toEqual(['preset-two']);
      expect(mentioned(hosted[2], /src\/ignored-\w+/gu)).toEqual(['src/ignored-one']);
    },
    TIMEOUT_MS,
  );

  it(
    'runs a package apart when an earlier run read its folder from another one',
    async () => {
      const root = tree({
        ...packageFiles('repo', {}, { workspaces: ['one'] }),
        ...inFolder('repo', packageFiles('one')),
        'repo/.gitignore': 'one/src/lib.ts\n',
      });
      const { sentBack, statuses, hosted, apart } = await hostedAndAlone(root, [
        'repo',
        'repo/one',
      ]);
      expect(hosted).toEqual(apart);
      expect(sentBack).toEqual(['one']);
      expect(statuses).toEqual([KEPT, RUN_ALONE_STATUS]);
    },
    TIMEOUT_MS,
  );

  it(
    'gives the errors of a process of its own when knip fails or a config exits',
    async () => {
      const root = tree({
        ...inFolder(
          'left',
          packageFiles('one', { '../tsconfig.json': '{ "extends": "not-installed" }' }),
        ),
        ...packageFiles('two', { '.eslintrc.js': 'process.exit(0);\n' }, LINTED),
        ...packageFiles('zero'),
        ...packageFiles('three'),
      });
      const { sentBack, statuses, hosted, apart } = await hostedAndAlone(root, [
        'zero',
        'left/one',
        'two',
        'three',
      ]);
      expect(hosted).toEqual(apart);
      expect(sentBack).toEqual(['one', 'two']);
      expect(statuses).toEqual([KEPT, FAILED, EXITED, KEPT]);
      expect(mentioned(hosted[6], /unused_\w+/gu)).toEqual(['unused_three']);
    },
    TIMEOUT_MS,
  );
});
