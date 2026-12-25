import { describe, expect, it } from 'vitest';
import { JSON_NULL } from '../analysis/typed/json-null.mts';
import { referenceTargets } from './facts-references.mts';
import { createResolver } from './facts-resolver.mts';
import { scannedFile } from './test-support/scanned-file.mts';
import type { AttributeUse, Reference, ScannedFile } from './typed/facts-types.mts';

const MIGRATION = 'shop/migrations/0001.py';
const FILES = ['shop/__init__.py', 'shop/models.py', MIGRATION, 'top.py'];
const MODULES = [
  { file: 'shop/__init__.py', module: 'shop', isPackage: true },
  { file: 'shop/models.py', module: 'shop.models', isPackage: false },
];
const resolver = createResolver(MODULES, FILES);

function targetsOf(extra: Partial<ScannedFile>) {
  return referenceTargets(MIGRATION, {
    scanned: { [MIGRATION]: scannedFile(extra) },
    resolver,
    referenceOnly: new Set([MIGRATION]),
  }).map(([, targets]) => targets);
}

describe('the files a string reference reaches', () => {
  it.each<[string, Reference, unknown]>([
    ['nothing for an unknown name', { name: 'gone.thing', dynamic: false }, []],
    ['nothing for an unknown loaded module', { name: 'gone', dynamic: true }, []],
    ['nothing for the submodules of an unknown package', { name: 'gone.*', dynamic: true }, []],
    [
      'the loaded module with the fetched names',
      { name: 'shop.models', dynamic: true },
      [{ to: 'shop/models.py', names: [{ name: 'run' }] }],
    ],
  ])('is %s', (_, reference, targets) => {
    expect(targetsOf({ references: [reference], fetchedNames: ['run'] })).toEqual([targets]);
  });
});

describe('the files an attribute use in a migration reaches', () => {
  const use = (module: string, name: string): AttributeUse => ({
    binding: { kind: 'import', module, level: 0, name },
    attributes: ['Order', 'objects'],
  });

  it.each<[string, AttributeUse, unknown]>([
    [
      'the imported submodule, with the first attribute',
      use('shop', 'models'),
      [{ to: 'shop/models.py', names: [{ name: 'Order' }] }],
    ],
    ['nothing for a name that is no submodule', use('shop', 'helper'), []],
    ['nothing for an unknown package', use('gone', 'models'), []],
  ])('is %s', (_, attributeUse, targets) => {
    expect(targetsOf({ attributeUses: [attributeUse] })).toEqual([targets]);
  });

  it('is nothing without attribute uses', () => {
    expect(targetsOf({})).toEqual([]);
  });
});

describe('the stem an import starts from', () => {
  it.each<[string, string, { level: number; module: string | typeof JSON_NULL }, unknown]>([
    [
      'none for an absolute import without a module',
      'top.py',
      { level: 0, module: JSON_NULL },
      undefined,
    ],
    ['the project root for a relative import there', 'top.py', { level: 1, module: JSON_NULL }, ''],
    ['the folder of the module name', 'shop/models.py', { level: 1, module: 'a.b' }, 'shop/a/b'],
  ])('is %s', (_, file, reference, stem) => {
    expect(resolver.baseStem(file, reference)).toBe(stem);
  });
});

describe('the stem of a module that the project root does not hold', () => {
  const files = ['rules/run.py', 'rules/walking/kept.py', 'rules/app/one.py', 'app/one.py'];
  const modules = files.map((file) => ({
    file,
    module: file.slice(0, -'.py'.length).replaceAll('/', '.'),
    isPackage: false,
  }));
  const beside = createResolver(modules, files, ['rules']);

  it.each<[string, string, string | undefined]>([
    ['a module beside a script', 'walking.kept', 'rules/walking/kept'],
    ['a package beside a script', 'walking', 'rules/walking'],
    ['nothing for a name no script folder holds', 'json', undefined],
    ['the module of the root first', 'app.one', 'app/one'],
  ])('is %s', (_, name, stem) => {
    expect(beside.moduleStem(name, 'rules/run.py')).toBe(stem);
  });

  it('is nothing for a file outside the folder of the script', () => {
    expect(beside.moduleStem('walking.kept', 'app/one.py')).toBeUndefined();
  });

  it('is nothing without a script', () => {
    expect(
      createResolver(modules, files).moduleStem('walking.kept', 'rules/run.py'),
    ).toBeUndefined();
  });
});
