import { mkdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { readChangedFiles, readComparisonChanges } from './comparison-changes.mts';
import { changedTestsKey, testedSources } from './tested-sources.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const MAIN = 'src/main/java';
const TEST = 'src/test/java';

function repository(files: Readonly<Record<string, string>>): string {
  return createGitRepository(files).root;
}

const reached = (root: string, tests: string[]) =>
  testedSources({ head: tests, base: [] }, { head: root, base: root }).sources;

describe('the production files a changed test reaches', () => {
  it('are those of its own default package, which a static wildcard import does not widen', () => {
    const root = repository({
      [`${MAIN}/Price.java`]: 'class Price {}\n',
      [`${MAIN}/shop/Stock.java`]: 'package shop;\nclass Stock {}\n',
      [`${TEST}/PriceTest.java`]: 'import static shop.Stock.*;\nclass PriceTest { Price p; }\n',
    });

    expect(reached(root, [`${TEST}/PriceTest.java`])).toEqual([`${MAIN}/Price.java`]);
  });

  it('take in the classes of a package the test imports with a wildcard', () => {
    const root = repository({
      [`${MAIN}/shop/Stock.java`]: 'package shop;\nclass Stock {}\n',
      [`${TEST}/CountTest.java`]: 'import shop.*;\nclass CountTest { Stock s; }\n',
    });

    expect(reached(root, [`${TEST}/CountTest.java`])).toEqual([`${MAIN}/shop/Stock.java`]);
  });

  it('are none for an empty test or for one that is no longer there', () => {
    const root = repository({
      [`${MAIN}/Price.java`]: 'class Price {}\n',
      [`${TEST}/EmptyTest.java`]: '',
    });

    expect(reached(root, [`${TEST}/EmptyTest.java`, `${TEST}/GoneTest.java`])).toEqual([]);
  });

  it('are listed once when two tests reach them and a listed file is deleted', () => {
    const root = repository({
      [`${MAIN}/Price.java`]: 'class Price {}\n',
      [`${MAIN}/shop/Price.java`]: 'package shop;\nclass Price {}\n',
      [`${TEST}/PriceTest.java`]: 'class PriceTest { Price p; }\n',
      [`${TEST}/OtherTest.java`]: 'class OtherTest { Price p; }\n',
    });
    rmSync(path.join(root, MAIN, 'shop/Price.java'));

    expect(reached(root, [`${TEST}/PriceTest.java`, `${TEST}/OtherTest.java`])).toEqual([
      `${MAIN}/Price.java`,
      `${MAIN}/shop/Price.java`,
    ]);
  });

  it('cannot be read from a test path that is a folder', () => {
    const root = repository({ [`${MAIN}/Price.java`]: 'class Price {}\n' });
    mkdirSync(path.join(root, TEST, 'DirTest.java'), { recursive: true });

    expect(() => reached(root, [`${TEST}/DirTest.java`])).toThrow('EISDIR');
  });

  it('key a deleted changed test as absent', () => {
    const root = repository({});

    expect(changedTestsKey({ touchedPaths: [`${TEST}/GoneTest.java`], headRoot: root })).toBe(
      JSON.stringify({ tests: [[`${TEST}/GoneTest.java`, 'absent']], reached: [] }),
    );
  });
});

describe('comparison reads that Git cannot answer', () => {
  it('are unknown outside a repository and fail when Git cannot start', () => {
    const folder = temporaryRoot('nitpicker-comparison-');
    writeFiles(folder, { 'base/.keep': '', 'head/.keep': '' });
    const roots = { base: path.join(folder, 'base'), head: path.join(folder, 'head') };

    expect(readComparisonChanges(roots)).toBeUndefined();
    expect(readChangedFiles(roots)).toBeUndefined();
    rmSync(folder, { recursive: true });
    expect(() => readComparisonChanges(roots)).toThrow('ENOENT');
    expect(() => readChangedFiles(roots)).toThrow('ENOENT');
  });
});
