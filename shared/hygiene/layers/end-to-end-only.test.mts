import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import type { FileMap } from '../../../core/diff/git/test-support/fixture-files.mts';
import { runHygieneCheck } from '../runner.mts';

const { createGitRepository } = useGitFixtures();
const RULE = 'only-end-to-end-covered';
const CODE = 'export const one = 1;\nexport const two = 2;\nexport const three = 3;\n';
const SOURCES: FileMap = {
  'src/a.ts': CODE,
  'service/src/main/java/app/Orders.java': CODE,
  'test/helpers.ts': CODE,
};

function istanbul(file: string, ran: readonly number[]): string {
  const lines = [1, 2, 3];
  return JSON.stringify({
    [file]: {
      statementMap: Object.fromEntries(lines.map((line) => [line, { start: { line } }])),
      s: Object.fromEntries(lines.map((line) => [line, ran.includes(line) ? 1 : 0])),
    },
  });
}

function lcov(file: string, ran: readonly number[]): string {
  const rows = [1, 2, 3].map((line) => `DA:${String(line)},${ran.includes(line) ? '1' : '0'}`);
  return [`SF:${file}`, ...rows, 'end_of_record', ''].join('\n');
}

function jacoco(ran: readonly number[]): string {
  const rows = [1, 2, 3].map(
    (line) => `<line nr="${String(line)}" mi="1" ci="${ran.includes(line) ? '1' : '0'}"/>`,
  );
  return `<report name="x"><group name="service"><package name="app"><sourcefile name="Orders.java">${rows.join('')}</sourcefile></package></group></report>`;
}

function project(reports: (root: string) => Readonly<Record<string, string>>): string {
  const { root } = createGitRepository(SOURCES);
  for (const [file, text] of Object.entries(reports(root))) {
    const target = path.join(root, 'layers', file);
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, text);
  }
  return root;
}

function check(root: string, baselineRoot?: string): string[] {
  return runHygieneCheck({
    check: 'repository-hygiene',
    projectRoot: root,
    testLayers: 'layers',
    liveRoot: root,
    baselineRoot,
  })
    .filter(({ rule }) => rule === RULE)
    .map((found) => `${found.path}: ${found.message.split(' run only')[0] ?? ''}`);
}

describe(RULE, () => {
  it('reports lines that only the end-to-end reports ran', () => {
    const root = project((at) => ({
      'unit/coverage-final.json': istanbul(path.join(at, 'src/a.ts'), [1]),
      'integration/lcov.info': lcov('src/a.ts', [2]),
      'end-to-end/lcov.info': lcov('src/a.ts', [1, 2, 3]),
    }));
    expect(check(root)).toEqual(['src/a.ts: src/a.ts: 1 line (3)']);
  });

  it('matches JaCoCo sources to the one tracked file that ends with their package path', () => {
    const root = project(() => ({
      'unit/jacoco.xml': jacoco([1]),
      'end-to-end/jacoco.xml': jacoco([1, 2, 3]),
    }));
    const file = 'service/src/main/java/app/Orders.java';
    expect(check(root)).toEqual([`${file}: ${file}: 2 lines (2-3)`]);
  });

  it('says nothing about lines no lower layer measured, test files or unknown paths', () => {
    const root = project((at) => ({
      'unit/lcov.info': lcov('test/helpers.ts', []),
      'end-to-end/lcov.info': [
        lcov('src/a.ts', [1]),
        lcov('test/helpers.ts', [1]),
        lcov('a.ts', [1]),
        lcov(path.join(at, '../elsewhere/src/a.ts'), [1]),
      ].join(''),
    }));
    expect(check(root)).toEqual([]);
  });

  it('shortens a long list of lines', () => {
    const apart = Array.from({ length: 40 }, (_, index) => index * 2 + 1);
    const rows = (count: number) => apart.map((line) => `DA:${String(line)},${String(count)}`);
    const report = (count: number) => ['SF:src/a.ts', ...rows(count), 'end_of_record'].join('\n');
    const root = project(() => ({
      'unit/lcov.info': report(0),
      'end-to-end/lcov.info': report(1),
    }));

    expect(check(root)).toEqual([expect.stringMatching(/40 lines \(1, 3, .*, \.\.\.\)$/u)]);
  });

  it('lists only the files a change touched', () => {
    const reports = {
      'unit/lcov.info': lcov('src/a.ts', []),
      'end-to-end/lcov.info': lcov('src/a.ts', [1]),
    };
    const root = project(() => reports);
    expect(
      check(
        root,
        project(() => ({})),
      ),
    ).toEqual([]);
  });

  it('says so when a layer is missing, and fails on a report it cannot read', () => {
    const partial = project(() => ({ 'unit/lcov.info': lcov('src/a.ts', []) }));
    expect(check(partial)).toHaveLength(1);
    const other = project(() => ({
      'unit/coverage-summary.json': '{"total": {"lines": {}}}',
      'unit/clover.xml': '<coverage/>',
      'unit/list.json': '[]',
      'end-to-end/lcov.info': lcov('src/a.ts', [1]),
    }));
    expect(check(other)).toHaveLength(1);
    const broken = project(() => ({ 'unit/results.json': '{' }));
    expect(() => check(broken)).toThrow('results.json cannot be read');
  });
});
