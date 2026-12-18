import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, expect, it } from 'vitest';
import { writeFileTree } from '../../../adapters/test-support/file-tree.mts';
import { withoutPackageApi } from './package-entries.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-package-api-')));
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function write(relative: string, text: string): void {
  writeFileTree(root, { [relative]: text });
}

const port = 'export interface Port { run(): void }\nexport interface Hidden { run(): void }\n';
const finding = (pkg: string, file: string, contract: string) => ({
  file: `${pkg}/${file}`,
  contract,
  method: 'run',
});

write('lib/package.json', JSON.stringify({ name: 'lib', exports: { '.': './dist/index.js' } }));
write(
  'lib/src/index.ts',
  "export * from './api/types.js';\nexport { Port as Contract } from './ports';\n",
);
write('lib/src/api/types.ts', 'export interface Type { isUnion(): boolean }\n');
write('lib/src/ports.ts', port);
write('lib/src/internal/store.ts', 'export interface Store { save(): void }\n');
write('app/package.json', JSON.stringify({ name: 'app', private: true, main: './src/index.ts' }));
write('app/src/index.ts', "export * from './ports';\n");
write('app/src/ports.ts', port);

it('drops contracts that a published package exports from its entry point', () => {
  const findings = [
    finding('lib', 'src/api/types.ts', 'Type'),
    finding('lib', 'src/ports.ts', 'Port'),
    finding('lib', 'src/ports.ts', 'Hidden'),
    finding('lib', 'src/internal/store.ts', 'Store'),
    finding('app', 'src/ports.ts', 'Port'),
  ];
  expect(withoutPackageApi(findings, root)).toEqual([
    finding('lib', 'src/ports.ts', 'Hidden'),
    finding('lib', 'src/internal/store.ts', 'Store'),
    finding('app', 'src/ports.ts', 'Port'),
  ]);
});

function apiFindings(pkg: string, names: string[]) {
  return names.map((name) => finding(pkg, `src/${name}.ts`, 'Port'));
}

it('follows string entries, arrays, namespace re-exports and re-export cycles', () => {
  write(
    'multi/package.json',
    JSON.stringify({
      name: 'multi',
      main: 'src/index.ts',
      bin: ['./src/cli.ts', './missing/none.js'],
      exports: { '.': { import: ['./src/loop-a.ts'] } },
      version: 1,
    }),
  );
  write(
    'multi/src/index.ts',
    "export * as space from './ns';\nexport { Port } from './named';\nexport { Alias } from './mid';\n",
  );
  write('multi/src/ns.ts', port);
  write('multi/src/named.ts', port);
  write(
    'multi/src/cli.ts',
    "export { Port as Alias } from './aliased';\nexport * from 'external';\n",
  );
  write('multi/src/aliased.ts', port);
  write(
    'multi/src/mid.ts',
    "export { Port as Alias, Skip } from './aliased';\nexport * as Nope from './hidden';\n",
  );
  write('multi/src/loop-a.ts', "export * from './loop-b';\n");
  write('multi/src/loop-b.ts', "export * from './loop-a';\nexport { Other } from './other';\n");
  write('multi/src/other.ts', port);
  write('multi/src/hidden.ts', port);
  const names = ['ns', 'named', 'aliased', 'other', 'hidden'];
  expect(withoutPackageApi(apiFindings('multi', names), root)).toEqual([
    finding('multi', 'src/other.ts', 'Port'),
    finding('multi', 'src/hidden.ts', 'Port'),
  ]);
});

it('keeps contracts of packages with no resolvable entry point', () => {
  write('bare/package.json', '{ not json');
  write('bare/src/ports.ts', port);
  write('empty/package.json', JSON.stringify({ name: 'empty', main: './nowhere.js' }));
  write('empty/src/ports.ts', port);
  const findings = [
    finding('bare', 'src/ports.ts', 'Port'),
    finding('empty', 'src/ports.ts', 'Port'),
  ];
  expect(withoutPackageApi(findings, root)).toEqual(findings);
});

it('keeps contracts of files outside any package', () => {
  write('loose/src/ports.ts', port);
  const findings = [finding('loose', 'src/ports.ts', 'Port')];
  expect(withoutPackageApi(findings, root)).toEqual(findings);
});
