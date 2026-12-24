import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { packageVersion } from '../../../../../dependency-versions/library-behaviour.mts';
import { projectDependencies } from '../project-files.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-project-files-'));
const modules = path.join(root, 'node_modules');
const declaration = path.join(modules, 'typeorm', 'index.d.ts');

function manifest(folder: string, content: string): void {
  mkdirSync(path.join(root, folder), { recursive: true });
  writeFileSync(path.join(root, folder, 'package.json'), content);
}

manifest('.', JSON.stringify({ dependencies: { pg: '1' } }));
manifest('app', JSON.stringify({ devDependencies: { mysql2: '1' } }));
manifest('node_modules/typeorm', JSON.stringify({ version: '0.3.1' }));
manifest('node_modules/nothing', 'null');
manifest('node_modules/numbered', JSON.stringify({ version: 2 }));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('projectDependencies', () => {
  it('collects the dependencies of every manifest above a file', () => {
    expect([...projectDependencies(path.join(root, 'app', 'a.ts'))].toSorted()).toStrictEqual([
      'mysql2',
      'pg',
    ]);
  });
});

describe('packageVersion', () => {
  it('reads the version of a package installed beside the declaration', () => {
    expect(packageVersion(declaration, 'typeorm')).toStrictEqual('0.3.1');
  });

  it.each([
    ['a declaration outside node_modules', path.join(root, 'a.d.ts'), 'typeorm'],
    ['a name that leaves node_modules', declaration, '../app'],
    ['a manifest that is not an object', declaration, 'nothing'],
    ['a version that is not text', declaration, 'numbered'],
    ['a package that is not installed', declaration, 'absent'],
  ])('knows no version for %s', (_name, file, name) => {
    expect(packageVersion(file, name)).toBeUndefined();
  });
});
