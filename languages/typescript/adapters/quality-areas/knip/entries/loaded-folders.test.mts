import { describe, expect, it } from 'vitest';
import { deadCodeIn } from './test-support/dead-code-project.mts';

const IMPORTS =
  "import { readdirSync, readFileSync } from 'node:fs';\nimport path from 'node:path';\n";
const HELPER = `${IMPORTS}export async function loadFolder(folder: string) {
  return Promise.all(readdirSync(folder).map((name) => import(path.join(folder, name))));
}
`;
const PROJECT = {
  'package.json': '{"name":"app","type":"module","private":true,"main":"./src/main.ts"}',
  'tsconfig.json':
    '{"compilerOptions":{"module":"NodeNext","allowImportingTsExtensions":true,"noEmit":true}}',
  'src/jobs/clean.ts': "console.info('clean');\n",
  'src/other/lost.ts': "console.info('lost');\n",
};
const LOST = 'files src/other/lost.ts';
const BOTH = ['files src/jobs/clean.ts', LOST];

async function deadWith(main: string, more: Readonly<Record<string, string>> = {}) {
  return deadCodeIn({ ...PROJECT, 'src/main.ts': `${IMPORTS}${main}\n`, ...more });
}

describe('the files of a folder that is loaded at run time', () => {
  it.each([
    ['a template with a fixed folder', 'await import(`./jobs/${process.argv[2]}.ts`);'],
    ['a text joined to a fixed folder', "await import('./jobs/' + process.argv[2]);"],
    [
      'names read through a URL',
      `const jobs = new URL('./jobs/', import.meta.url);
for (const job of readdirSync(jobs)) { await import(new URL(job, jobs).href); }`,
    ],
    [
      'names joined to a folder in a constant',
      `const jobs = path.join(import.meta.dirname, 'jobs');
for (const job of readdirSync(jobs)) { await import(path.join(jobs, job)); }`,
    ],
    [
      'names that are filtered first',
      `const jobs = path.resolve(import.meta.dirname, 'jobs');
const names = readdirSync(jobs).filter((name) => name.endsWith('.ts'));
await Promise.all(names.map(async (name) => import(path.join(jobs, name))));`,
    ],
  ])('are used: %s', async (_form, main) => {
    expect(await deadWith(main)).toEqual([LOST]);
  });

  it('are used when a helper of the project gets the folder', async () => {
    const main = `import { loadFolder } from './load.ts';
await loadFolder(path.join(import.meta.dirname, 'jobs'));`;

    expect(await deadWith(main, { 'src/load.ts': HELPER })).toEqual([LOST]);
  });

  it('are used when a CommonJS file requires them', async () => {
    const more = {
      'src/legacy.cjs': `const { readdirSync } = require('node:fs');
const path = require('node:path');
for (const name of readdirSync(path.join(__dirname, 'jobs'))) {
  require(path.join(__dirname, 'jobs', name));
}
`,
    };

    expect(await deadWith("import './legacy.cjs';", more)).toEqual([LOST]);
  });

  it('are used, not only by tests, when a test imports one of them too', async () => {
    const more = {
      'src/jobs/mail.ts': 'export const mail = 1;\n',
      'src/jobs/mail.test.ts': "import { mail } from './mail.ts';\nconsole.info(mail);\n",
    };

    expect(await deadWith('await import(`./jobs/${process.argv[2]}.ts`);', more)).toEqual([LOST]);
  });

  it('are used when they are the migrations of .sequelizerc', async () => {
    const more = {
      '.sequelizerc': `const path = require('path');
module.exports = { 'migrations-path': path.resolve('src', 'migrations') };
`,
      'src/migrations/20240101-first.cjs': 'module.exports = { up() {}, down() {} };\n',
    };

    expect(await deadWith('await import(`./jobs/${process.argv[2]}.ts`);', more)).toEqual([LOST]);
  });
});

describe('the files of a folder that is not loaded', () => {
  it.each([
    [
      'its names are only shown',
      "console.info(readdirSync(path.join(import.meta.dirname, 'jobs')));",
    ],
    [
      'its files are only read as text',
      `const jobs = path.join(import.meta.dirname, 'jobs');
for (const job of readdirSync(jobs)) { console.info(readFileSync(path.join(jobs, job), 'utf8')); }`,
    ],
    ['the imported name comes from outside', "await import(process.argv[2] ?? '');"],
  ])('are reported when %s', async (_form, main) => {
    expect(await deadWith(main)).toEqual(BOTH);
  });

  it('are reported when only an unused helper would load them', async () => {
    const unused = ['files src/jobs/clean.ts', 'files src/load.ts', LOST];

    expect(await deadWith("console.info('app');", { 'src/load.ts': HELPER })).toEqual(unused);
  });
});
