import { describe, expect, it } from 'vitest';
import { deadCodeIn } from './test-support/dead-code-project.mts';

const MODULE = '"type":"module","private":true';
const OPTIONS = '"module":"ESNext","moduleResolution":"Bundler","allowImportingTsExtensions":true';
const LIBRARY = {
  'package.json': '{"name":"repo","private":true,"workspaces":["packages/*"]}',
  'packages/lib/package.json': `{"name":"@acme/lib",${MODULE},"main":"./src/index.ts"}`,
  'packages/lib/tsconfig.json': `{"compilerOptions":{${OPTIONS}}}`,
  'packages/lib/src/index.ts': 'export const start = 1;\n',
  'packages/lib/src/price.ts':
    'export const net = 1;\nexport const gross = 2;\nexport type Money = { cents: number };\n',
  'packages/lib/src/nobody.ts': 'export const nobody = 1;\n',
  'packages/app/package.json': `{"name":"@acme/app",${MODULE},"main":"./src/main.ts"}`,
  'packages/app/tsconfig.json': `{"compilerOptions":{${OPTIONS},"paths":{
    "#lib/*":["../lib/src/*"],"#price":["../lib/src/price.ts"],"#other/*":["./src/*"]}}}`,
};
const NOBODY = ['files src/nobody.ts'];
const BOTH = ['files src/nobody.ts', 'files src/price.ts'];

async function deadInLibrary(main: string, more: Readonly<Record<string, string>> = {}) {
  return deadCodeIn({ ...LIBRARY, 'packages/app/src/main.ts': main, ...more }, 'packages/lib');
}

describe('a file that a sibling package reaches without the package name', () => {
  it.each([
    ['a relative path with its extension', "import { net } from '../../lib/src/price.ts';"],
    ['a relative path without one', "import { net } from '../../lib/src/price';"],
    ['an alias with a wildcard', "import { net } from '#lib/price';"],
    ['an exact alias', "import { net } from '#price';"],
    ['a re-export', "export { net } from '../../lib/src/price';"],
    ['a namespace import', "import * as price from '#lib/price';\nconsole.info(price);"],
    ['a star re-export', "export * from '../../lib/src/price';"],
    ['import()', "console.info(await import('../../lib/src/price'));"],
    ['the package name', "import { net } from '@acme/lib/src/price';"],
  ])('is used through %s', async (_form, line) => {
    expect(await deadInLibrary(`${line}\nconsole.info('app');\n`)).toEqual(NOBODY);
  });

  it('is used when only its type is imported', async () => {
    const main = "import type { Money } from '../../lib/src/price';\nexport type Paid = Money;\n";

    expect(await deadInLibrary(main)).toEqual(NOBODY);
  });

  it('has no unused export left when the library uses only one of them itself', async () => {
    const more = {
      'packages/lib/src/index.ts': "import { net } from './price';\nexport const start = net;\n",
    };
    const main = "import { gross } from '../../lib/src/price';\nconsole.info(gross);\n";

    expect(await deadInLibrary(main, more)).toEqual(NOBODY);
  });

  it('is used when the path ends at the folder of its index file', async () => {
    const more = { 'packages/lib/src/tax/index.ts': 'export const rate = 19;\n' };
    const main = "import { rate } from '../../lib/src/tax';\nconsole.info(rate);\n";

    expect(await deadInLibrary(main, more)).toEqual(BOTH);
  });

  it('is used through an alias of a tsconfig that the sibling extends', async () => {
    const more = {
      'tsconfig.base.json': `{"compilerOptions":{${OPTIONS},"paths":{"~lib/*":["./packages/lib/src/*"]}}}`,
      'packages/app/tsconfig.json': '{"extends":"../../tsconfig.base.json"}',
    };
    const main = "import { net } from '~lib/price';\nconsole.info(net);\n";

    expect(await deadInLibrary(main, more)).toEqual(NOBODY);
  });
});

describe('a file that no sibling package reaches', () => {
  it('is reported when nothing imports it', async () => {
    expect(await deadInLibrary("console.info('app');\n")).toEqual(BOTH);
  });

  it('is reported when the sibling imports its own file of the same name', async () => {
    const more = { 'packages/app/src/price.ts': 'export const net = 1;\n' };
    const main = "import { net } from '#other/price';\nconsole.info(net);\n";

    expect(await deadInLibrary(main, more)).toEqual(BOTH);
  });

  it('is reported when the path stands only in a comment', async () => {
    const main = "// import { net } from '../../lib/src/price';\nconsole.info('app');\n";

    expect(await deadInLibrary(main)).toEqual(BOTH);
  });

  it('is reported when only a test of the sibling imports it', async () => {
    const test = "import { net } from '../../lib/src/price';\nconsole.info(net);\n";

    expect(
      await deadInLibrary("console.info('app');\n", { 'packages/app/src/main.test.ts': test }),
    ).toEqual(BOTH);
  });
});
