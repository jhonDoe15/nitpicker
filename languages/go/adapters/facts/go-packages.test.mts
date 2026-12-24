import { describe, expect, it } from 'vitest';
import { goPackages } from '../typed/go-readers.mts';

function file(
  path: string,
  name: string,
  { test = false, constrained = false }: { test?: boolean; constrained?: boolean } = {},
) {
  return { path, package: name, test, generated: false, constrained };
}

const REPORT = {
  files: [
    file('main.go', 'main'),
    file('lib/a.go', 'lib'),
    file('lib/zgen.go', 'main', { constrained: true }),
    file('lib/a_test.go', 'lib_test', { test: true }),
    file('internal/store/store.go', 'store'),
    file('tools/gen.go', 'main', { constrained: true }),
  ],
};

describe('Go packages', () => {
  it('names a folder after the files every build compiles, not an ignored generator', () => {
    const packages = goPackages(REPORT, 'example.com/shop');

    expect(packages.directories.map((directory) => packages.nameOf(directory))).toEqual([
      'main',
      'store',
      'lib',
      'main',
    ]);
    expect(packages.mains).toEqual(['', 'tools']);
  });

  it('publishes library packages of a fetchable module outside internal folders', () => {
    const packages = goPackages(REPORT, 'example.com/shop');

    expect(packages.directories.filter((directory) => packages.isPublished(directory))).toEqual([
      'lib',
    ]);
    expect(goPackages(REPORT, 'shop').isPublished('lib')).toBe(false);
  });

  it('maps an import path of the module to its folder', () => {
    const packages = goPackages(REPORT, 'example.com/shop');

    expect(
      ['example.com/shop', 'example.com/shop/lib', 'example.com/shopping', 'fmt'].map((path) =>
        packages.directoryOfImport(path),
      ),
    ).toEqual(['', 'lib', undefined, undefined]);
  });
});

describe('Go folders the report says little about', () => {
  const tied = goPackages({ files: [file('a/x.go', 'one'), file('a/y.go', 'two')] }, 'shop');

  it('keeps the first package name of a tie, and has none for an unknown folder', () => {
    expect([tied.nameOf('a'), tied.nameOf(undefined), tied.nameOf('b')]).toEqual([
      'one',
      undefined,
      undefined,
    ]);
  });

  it('imports the root folder as the module itself, and only folders it knows', () => {
    expect([tied.importPathOf(''), tied.importPathOf('a')]).toEqual(['shop', 'shop/a']);
    expect(tied.directoryOfImport('shop/b')).toBeUndefined();
    expect(goPackages({ files: [] }).directoryOfImport('fmt')).toBeUndefined();
  });
});
