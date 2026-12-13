import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, expect, it } from 'vitest';
import { withoutPackageApi } from './package-entries.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-package-api-')));
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function write(relative: string, text: string): void {
  const file = path.join(root, relative);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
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
