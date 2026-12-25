import { describe, expect, it } from 'vitest';
import { deadCodeIn } from '../../knip/entries/test-support/dead-code-project.mts';

const PROJECT = {
  'package.json': '{"name":"app","type":"module","private":true,"main":"./src/main.ts"}',
  'tsconfig.json':
    '{"compilerOptions":{"module":"NodeNext","allowImportingTsExtensions":true,"noEmit":true}}',
};
const LOADS_JOBS = 'await import(`./jobs/${process.argv[2]}.ts`);\n';

describe('the files that loaders use', () => {
  it('are used through a loader that another loader loads', async () => {
    const found = await deadCodeIn({
      ...PROJECT,
      'src/main.ts': LOADS_JOBS,
      'src/jobs/clean.ts': 'await import(`../steps/${process.argv[3]}.ts`);\n',
      'src/steps/first.ts': 'export const first = 1;\n',
    });

    expect(found).toEqual([]);
  });

  it('stay reported when unused loaders only load each other', async () => {
    const found = await deadCodeIn({
      ...PROJECT,
      'src/main.ts': "console.info('app');\n",
      'src/spare.ts': LOADS_JOBS,
      'src/jobs/clean.ts': 'await import(`../${process.argv[3]}.ts`);\n',
    });

    expect(found).toEqual(['files src/jobs/clean.ts', 'files src/spare.ts']);
  });

  it('are found from a script outside the source folder, but not from a test', async () => {
    const files = {
      ...PROJECT,
      'src/main.ts': "console.info('app');\n",
      'src/jobs/[clean].ts': "console.info('clean');\n",
    };
    const loads = 'await import(`../src/jobs/${process.argv[2]}.ts`);\n';

    expect(await deadCodeIn({ ...files, 'bin/run.mjs': loads })).toEqual([]);
    expect(await deadCodeIn({ ...files, 'test/run.test.ts': loads })).toEqual([
      'files src/jobs/[clean].ts',
    ]);
  });
});
