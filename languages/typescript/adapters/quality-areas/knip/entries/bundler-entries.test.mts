import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { bundlerEntries, conventionalEntries } from './bundler-entries.mts';

const root = mkdtempSync(path.join(tmpdir(), 'bundler-entries-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function projectWith(files: Readonly<Record<string, string>>): string {
  const folder = mkdtempSync(path.join(root, 'project-'));
  for (const [name, text] of Object.entries(files)) {
    writeFileSync(path.join(folder, name), text);
  }
  return folder;
}

const ANY = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';

describe('bundler entries', () => {
  it('are none for a folder that does not exist', () => {
    expect(bundlerEntries(path.join(root, 'missing'))).toEqual([]);
  });

  it.each(['../vite.config.ts', 'nested/vite.config.ts'])(
    'refuse a listed name that leaves the project: %s',
    (name) => {
      const folder = projectWith({ 'vite.config.ts': "entry: './src/a.ts'\n" });

      expect(bundlerEntries(folder, () => [name])).toEqual([]);
    },
  );

  it('are none for configs that are not bundler configs', () => {
    const folder = projectWith({ 'rollup.config.js': "entry: './src/a.ts',\n", 'webpack.txt': '' });

    expect(bundlerEntries(folder)).toEqual([]);
  });

  it.each([
    [
      'a string ending at a line',
      "module.exports = { entry: './src/main.ts',\n};\n",
      ['src/main.ts'],
    ],
    ['a string ending the file', "entry: './src/main.ts'", ['src/main.ts']],
    [
      'a list and an object',
      "entry: { app: './src/app.tsx', admin: ['./src/admin'] },\ninput: ['./src/rollup.js'],\n",
      ['src/app.tsx', `src/admin.${ANY}`, `src/admin/index.${ANY}`, 'src/rollup.js'],
    ],
    ['a call', "entry: resolve('./src/called.ts')\n", ['src/called.ts']],
    [
      'assets and computed paths',
      "entry: ['./src/index.html', './src/a b.ts', `./src/${name}.ts`]\n",
      [],
    ],
    ['a path above the project', "entry: '../shared/main.ts'\n", []],
    ['a key without a value', 'entry: ', []],
    [
      'a list that never closes',
      `entry: ['./src/open.ts', ${' '.repeat(5000)}'./src/late.ts'`,
      ['src/open.ts'],
    ],
  ])('are read from %s', (_, text, expected) => {
    expect(bundlerEntries(projectWith({ 'webpack.config.js': text }))).toEqual(expected);
  });

  it('are read from every bundler config next to the manifest', () => {
    const folder = projectWith({
      'vite.config.mts': "entry: './src/vite.ts',\n",
      'rspack.dev.config.cjs': "entry: './src/rspack.ts',\n",
    });

    expect(bundlerEntries(folder).toSorted()).toEqual(['src/rspack.ts', 'src/vite.ts']);
  });
});

describe('conventional entries', () => {
  it('sit in every source root', () => {
    const names = `{index,main,root,entry}.${ANY}`;

    expect(conventionalEntries(['.', 'src', 'lib/app'])).toEqual([
      names,
      `src/${names}`,
      `lib/app/${names}`,
    ]);
  });
});
