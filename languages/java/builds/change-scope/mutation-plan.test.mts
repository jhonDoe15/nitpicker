import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  fixtureGit,
  useGitFixtures,
} from '../../../../core/diff/git/test-support/git-repository.mts';
import { defined } from '../test-support/defined.mts';
import type { MutationPlan } from './mutation-plan.mts';
import type { JavaFinding, JavaPolicy } from '../../adapters/typed/java-values.mts';
import { comparisonMutationPlan, mutationPlanOf } from './mutation-plan.mts';
import { isJvmTestPath } from './jvm-paths.mts';
import { MAX_TESTED_SOURCES, changedTestsKey } from './tested-sources.mts';

type Roots = { readonly base: string; readonly head: string };

const MAIN = 'src/main/java/shop';
const TEST = 'src/test/java/shop';
const PRICE = [
  'package shop;',
  '',
  'public class Price {',
  '  public int total(int count) {',
  '    return count * 2;',
  '  }',
  '}',
  '',
].join('\n');
const PRICE_TEST = [
  'package shop;',
  '',
  'import shop.money.Money;',
  '',
  'class PriceTest {',
  '  void totals() {',
  '    new Price().total(Money.ONE);',
  '  }',
  '}',
  '',
].join('\n');

const { createGitRepository } = useGitFixtures();

function snapshots(
  headChanges: Readonly<Record<string, string>> = {},
  removed: readonly string[] = [],
  baseFiles: Readonly<Record<string, string>> = {},
): Roots {
  const { root } = createGitRepository({
    ...baseFiles,
    [`${MAIN}/Price.java`]: PRICE,
    [`${MAIN}/Stock.java`]: 'package shop;\n\npublic class Stock {}\n',
    [`${MAIN}/money/Money.java`]: 'package shop.money;\n\npublic class Money {}\n',
    [`${MAIN}/other/Price.java`]: 'package shop.other;\n\npublic class Price {}\n',
    [`${TEST}/PriceTest.java`]: PRICE_TEST,
  });
  const base = path.join(root, '.base-worktree');
  fixtureGit(root, ['worktree', 'add', '-q', '--detach', '.base-worktree', 'HEAD']);
  for (const file of removed) {
    rmSync(path.join(root, file));
  }
  for (const [file, contents] of Object.entries(headChanges)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), contents);
  }
  fixtureGit(root, ['add', '-A', '--', ':!.base-worktree']);
  fixtureGit(root, ['-c', 'commit.gpgsign=false', 'commit', '-q', '--allow-empty', '-m', 'head']);
  return { base, head: root };
}

function headPlan(roots: Roots, policy: JavaPolicy = {}): MutationPlan | undefined {
  return comparisonMutationPlan(roots.head, {
    snapshot: 'head',
    baselineRoot: roots.base,
    ...policy,
  });
}

function basePlan(roots: Roots): MutationPlan {
  return defined(comparisonMutationPlan(roots.base, { snapshot: 'base', policyRoot: roots.head }));
}

function survivor(file: string, line: number): JavaFinding {
  return {
    tool: 'pit',
    rule: 'mutant-survived',
    path: file,
    identity: `${file}:${String(line)}`,
    location: { line },
  };
}

describe('mutation in a comparison', () => {
  it('mutates the changed classes on head and nothing on base when no test changed', () => {
    const roots = snapshots({ [`${MAIN}/Price.java`]: PRICE.replace('count * 2', 'count * 3') });

    const head = defined(headPlan(roots));

    expect(head.scope).toEqual([`${MAIN}/Price.java`]);
    expect([...head.changedOnly]).toEqual([[`${MAIN}/Price.java`, [[5, 5]]]]);
    expect(basePlan(roots).scope).toEqual([]);
  });

  it('keeps mutants of a changed class only on the changed lines', () => {
    const roots = snapshots({ [`${MAIN}/Price.java`]: PRICE.replace('count * 2', 'count * 3') });
    const plan = mutationPlanOf(roots.head, {
      policy: { snapshot: 'head', baselineRoot: roots.base },
    });
    const kept = survivor(`${MAIN}/Price.java`, 5);
    const other = { ...survivor(`${MAIN}/Price.java`, 4), tool: 'pmd' };

    expect(plan.options.policy?.['mutationScope']).toEqual([`${MAIN}/Price.java`]);
    const summary = { tool: 'pit', rule: 'mutation-summary', path: '.', identity: 'status:Killed' };

    expect(plan.findings([kept, survivor(`${MAIN}/Price.java`, 4), other, summary])).toEqual([
      kept,
      other,
    ]);
  });

  it('mutates the classes a changed test uses on both sides, and reports all their mutants', () => {
    const roots = snapshots({ [`${TEST}/PriceTest.java`]: PRICE_TEST.replace('ONE', 'TWO') });
    const reached = [`${MAIN}/Price.java`, `${MAIN}/money/Money.java`];

    const head = defined(headPlan(roots));

    expect(head.scope).toEqual(reached);
    expect(head.changedOnly.size).toBe(0);
    expect(basePlan(roots).scope).toEqual(reached);
  });

  it('follows a deleted test on its base version', () => {
    const roots = snapshots({}, [`${TEST}/PriceTest.java`]);

    expect(defined(headPlan(roots)).scope).toEqual([
      `${MAIN}/Price.java`,
      `${MAIN}/money/Money.java`,
    ]);
  });

  it('applies the paths of the run to the head side', () => {
    const roots = snapshots({
      [`${MAIN}/Price.java`]: PRICE.replace('count * 2', 'count * 3'),
      [`${MAIN}/Stock.java`]: 'package shop;\n\npublic class Stock { int count; }\n',
    });

    expect(defined(headPlan(roots, { mutationScope: [`${MAIN}/Stock.java`] })).scope).toEqual([
      `${MAIN}/Stock.java`,
    ]);
  });

  it('caps the classes reached through changed tests and names the rest', () => {
    const names = Array.from({ length: 12 }, (_, index) => `Part${String(index)}`);
    const parts = Object.fromEntries(
      names.map((name) => [`${MAIN}/${name}.java`, `package shop;\n\npublic class ${name} {}\n`]),
    );
    const created = names.map((name) => `new ${name}()`).join(', ');
    const test = `package shop;\n\nclass PartsTest {\n  Object[] all = { ${created} };\n}\n`;
    const roots = snapshots({ [`${TEST}/PartsTest.java`]: test }, [], parts);

    const head = defined(headPlan(roots));

    expect(head.scope.filter((file) => file.includes('Part'))).toHaveLength(MAX_TESTED_SOURCES);
    expect(
      head.notices.map(({ rule, path: file, classification }) => [rule, file, classification]),
    ).toEqual([['tested-modules-capped', `${MAIN}/Part10.java`, 'descriptive']]);
  });

  it('counts the capped classes it does not name', () => {
    const names = Array.from({ length: 14 }, (_, index) => `Part${String(index + 10)}`);
    const parts = Object.fromEntries(
      names.map((name) => [`${MAIN}/${name}.java`, `package shop;\n\npublic class ${name} {}\n`]),
    );
    const created = names.map((name) => `new ${name}()`).join(', ');
    const test = `package shop;\n\nclass PartsTest {\n  Object[] all = { ${created} };\n}\n`;
    const [notice] = defined(
      headPlan(snapshots({ [`${TEST}/PartsTest.java`]: test }, [], parts)),
    ).notices;

    expect(notice?.message).toBe(
      'The changed tests reach more than 10 production source files, so weaker tests were not ' +
        `checked in ${MAIN}/Part20.java, ${MAIN}/Part21.java, ${MAIN}/Part22.java and 1 more. ` +
        'Run `nitpicker --all` to mutate every class.',
    );
  });

  it('drops a mutant of a changed class that names no line', () => {
    const roots = snapshots({
      [`${MAIN}/Stock.java`]: 'package shop;\n\npublic class Stock { int n; }\n',
    });
    const plan = mutationPlanOf(roots.head, {
      policy: { snapshot: 'head', baselineRoot: roots.base },
    });
    const { location: _location, ...unplaced } = survivor(`${MAIN}/Stock.java`, 3);

    expect(plan.findings([unplaced, survivor(`${MAIN}/Stock.java`, 3)])).toEqual([
      survivor(`${MAIN}/Stock.java`, 3),
    ]);
  });

  it('changes nothing outside a comparison or in a quick run', () => {
    const roots = snapshots({ [`${MAIN}/Price.java`]: PRICE.replace('count * 2', 'count * 3') });
    const options = { policy: { snapshot: 'head' } };

    expect(comparisonMutationPlan(roots.head, { snapshot: 'head' })).toBeUndefined();
    expect(headPlan(roots, { quick: true })).toBeUndefined();
    expect(
      comparisonMutationPlan(roots.head, { snapshot: 'base', policyRoot: roots.head }),
    ).toBeUndefined();
    expect(mutationPlanOf(roots.head, options).options).toBe(options);
  });

  it('mutates as before when a root is not a Git checkout', () => {
    const roots = snapshots();
    const copy = mkdtempSync(path.join(tmpdir(), 'nitpicker-plan-'));
    cpSync(path.join(roots.head, 'src'), path.join(copy, 'src'), { recursive: true });

    try {
      expect(headPlan({ base: roots.base, head: copy })).toBeUndefined();
    } finally {
      rmSync(copy, { recursive: true, force: true });
    }
  });
});

describe('a production file moved on head', () => {
  it('is mutated at its base path on base and at its head path on head', () => {
    const roots = snapshots(
      {
        [`${MAIN}/stock/Stock.java`]: 'package shop.stock;\n\npublic class Stock {}\n',
        [`${TEST}/StockTest.java`]:
          'package shop;\n\nimport shop.stock.Stock;\n\nclass StockTest {}\n',
      },
      [`${MAIN}/Stock.java`],
    );

    expect(basePlan(roots).scope).toEqual([`${MAIN}/Stock.java`]);
    expect(defined(headPlan(roots)).scope).toEqual([`${MAIN}/stock/Stock.java`]);
  });
});

describe('JVM test paths', () => {
  it.each([
    ['src/test/java/a/ATest.java', true],
    ['module/src/integrationTest/kotlin/a/A.kt', true],
    ['src/it/java/a/A.java', true],
    ['src/testFixtures/java/a/Fixture.java', true],
    ['test/a/A.java', true],
    ['src/main/java/a/Test.java', false],
    ['src/main/java/a/testing/A.java', false],
    ['src/main/java/com/acme/test/Fixture.java', false],
    ['tests/src/main/java/A.java', false],
    ['src/contest/java/A.java', false],
    ['src/functional-test/java/A.java', true],
    ['src/test/resources/a.json', false],
  ])('%s is a test: %s', (file, expected) => {
    expect(isJvmTestPath(file)).toBe(expected);
  });

  it('keys the base by the changed tests and their head contents, only in full runs', () => {
    const roots = snapshots({ [`${TEST}/PriceTest.java`]: PRICE_TEST.replace('ONE', 'TWO') });
    const touchedPaths = [`${TEST}/PriceTest.java`, `${MAIN}/Price.java`, 'README.md'];
    const key = changedTestsKey({ touchedPaths, headRoot: roots.head, quick: false });

    expect(JSON.parse(defined(key))).toEqual({
      tests: [[`${TEST}/PriceTest.java`, expect.stringMatching(/^[0-9a-f]{64}$/u)]],
      reached: [`${MAIN}/Price.java`, `${MAIN}/money/Money.java`],
    });
    expect(changedTestsKey({ touchedPaths, headRoot: roots.base, quick: false })).not.toBe(key);
    expect(changedTestsKey({ touchedPaths, headRoot: roots.head, quick: true })).toBeUndefined();
  });

  it('keys the base by what the changed tests reach on head', () => {
    const edited = { [`${TEST}/PriceTest.java`]: PRICE_TEST.replace('ONE', 'TWO') };
    const touchedPaths = [`${TEST}/PriceTest.java`];
    const key = (roots: Roots) =>
      changedTestsKey({ touchedPaths, headRoot: roots.head, quick: false });

    expect(key(snapshots(edited, [`${MAIN}/money/Money.java`]))).not.toBe(key(snapshots(edited)));
  });

  it('keys a comparison without changed tests apart from a base snapshot', () => {
    const roots = snapshots();

    expect(
      JSON.parse(
        defined(
          changedTestsKey({ touchedPaths: ['README.md'], headRoot: roots.head, quick: false }),
        ),
      ),
    ).toEqual({ tests: [], reached: [] });
  });

  it('gives a comparison without changed tests the key that publishing the base writes', () => {
    const roots = snapshots();
    const key = (touchedPaths: readonly string[]) =>
      changedTestsKey({ touchedPaths, headRoot: roots.head, quick: false });

    expect(key([`${MAIN}/Price.java`, 'README.md'])).toBe(key([]));
    expect(key([])).not.toBe(key([`${TEST}/PriceTest.java`]));
  });
});
