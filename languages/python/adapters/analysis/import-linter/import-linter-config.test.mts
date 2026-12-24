import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { readImportLinterConfig } from './import-linter-config.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';

const { temporaryRoot } = useGitFixtures();

function project(files: Readonly<Record<string, string>>) {
  const root = temporaryRoot('nitpicker-import-linter-config-');
  for (const [file, text] of Object.entries(files)) {
    writeFileSync(path.join(root, file), text);
  }
  return root;
}

const INI = '[importlinter]\nroot_package = shop\n';
const TOML = '[tool.importlinter]\nroot_package = "store"\n';

describe('the import-linter config the contracts come from', () => {
  it('reads setup.cfg, then .importlinter, then pyproject.toml, as import-linter does', () => {
    const fileOf = (files: Readonly<Record<string, string>>) =>
      fieldOf(readImportLinterConfig(project(files)), 'file');

    expect(fileOf({ 'setup.cfg': INI, '.importlinter': INI, 'pyproject.toml': TOML })).toBe(
      'setup.cfg',
    );
    expect(fileOf({ 'setup.cfg': '[metadata]\n', '.importlinter': INI })).toBe('.importlinter');
    expect(fileOf({ '.importlinter': '[other]\n', 'pyproject.toml': TOML })).toBe('pyproject.toml');
    expect(fileOf({ 'tox.ini': INI })).toBe(undefined);
  });

  it('reads the contracts of an ini file with their lists', () => {
    const root = project({
      '.importlinter': `${INI}\n[importlinter:contract:layers]\nname = Layers\ntype = layers\nlayers =\n    shop.api\n    shop.domain\n`,
    });

    expect(readImportLinterConfig(root)).toEqual({
      file: '.importlinter',
      session: { root_package: 'shop' },
      contracts: [
        {
          id: 'layers',
          options: { name: 'Layers', type: 'layers', layers: ['shop.api', 'shop.domain'] },
        },
      ],
    });
  });

  it('reads the contracts of pyproject.toml with booleans spelled as import-linter does', () => {
    const root = project({
      'pyproject.toml': `${TOML}\n[[tool.importlinter.contracts]]\nname = "No db"\ntype = "forbidden"\nsource_modules = ["store.api"]\nforbidden_modules = ["store.db"]\nallow_indirect_imports = true\n`,
    });

    expect(readImportLinterConfig(root)).toEqual({
      file: 'pyproject.toml',
      session: { root_package: 'store' },
      contracts: [
        {
          id: 'No db',
          options: {
            name: 'No db',
            type: 'forbidden',
            source_modules: ['store.api'],
            forbidden_modules: ['store.db'],
            allow_indirect_imports: 'True',
          },
        },
      ],
    });
  });

  it('names the file that does not parse', () => {
    const root = project({ 'pyproject.toml': '[tool.importlinter\n' });

    expect(() => {
      readImportLinterConfig(root);
    }).toThrow(/^pyproject\.toml: /);
  });
});

describe('contracts that pyproject.toml leaves unnamed', () => {
  it('are numbered, and a false option is spelled as import-linter does', () => {
    const root = project({
      'pyproject.toml': `${TOML}\n[[tool.importlinter.contracts]]\ntype = "layers"\nexhaustive = false\n`,
    });

    expect(readImportLinterConfig(root)).toEqual({
      file: 'pyproject.toml',
      session: { root_package: 'store' },
      contracts: [{ id: '0', options: { type: 'layers', exhaustive: 'False' } }],
    });
  });
});
