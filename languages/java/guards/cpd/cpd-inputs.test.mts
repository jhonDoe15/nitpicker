import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { readCpdXml } from './xml/cpd-xml.mts';
import { coveredByCpd, cpdClones, cpdParser, readCpdFindings } from '../cpd-duplicates.mts';

const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const BLOCK = [
  'int total(int rate) {',
  '  int total = 0;',
  ...Array.from({ length: 12 }, (_, index) => `    total += compute(${String(index)}) * rate;`),
  '  return total;',
  '}',
];

function duplication(first: number, second: number): string {
  const file = (name: string, line: number) =>
    `<file path="${name}.java" line="${String(line)}" endline="${String(line + 15)}"/>`;
  return `<duplication lines="16" tokens="120">${file('A', first)}${file('B', second)}</duplication>`;
}

function project(xml: string) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-cpd-inputs-'));
  roots.push(root);
  const reportRoot = path.join(root, 'build');
  mkdirSync(reportRoot);
  writeFileSync(path.join(reportRoot, 'cpd.xml'), `<pmd-cpd>${xml}</pmd-cpd>`);
  for (const name of ['A', 'B']) {
    writeFileSync(
      path.join(root, `${name}.java`),
      ['class X {', ...BLOCK, ...BLOCK, '}'].join('\n'),
    );
  }
  return { root, reportRoot };
}

describe('a CPD report', () => {
  it.each(['', '<file path="." line="1" endline="1"/>'])(
    'has no clone for a duplication that names fewer than two files: %s',
    (files) => {
      const xml = `<pmd-cpd><duplication lines="1" tokens="1">${files}</duplication></pmd-cpd>`;

      expect(cpdClones(readCpdXml(xml, String), '.')).toEqual([]);
    },
  );

  it('reports both copies when the same block is repeated twice between two files', () => {
    const { root, reportRoot } = project(duplication(2, 2) + duplication(18, 18));

    const findings = readCpdFindings(reportRoot, {
      projectRoot: root,
      sourceRoots: ['.'],
      testRoots: [],
      module: undefined,
    });

    expect(findings).toHaveLength(2);
  });

  it('covers a clone that does not say how long it is by its first line', () => {
    const { root, reportRoot } = project(duplication(2, 2));
    const covered = coveredByCpd([{ reportRoot }], root);
    const clone = (line: number) => ({
      first: { file: 'A.java', line },
      second: { file: 'B.java', line },
    });

    expect([covered(clone(17)), covered(clone(18))]).toEqual([true, false]);
  });

  it('shares one parse between the findings and the jscpd check of a run', () => {
    const { root, reportRoot } = project(duplication(2, 2));
    const parse = cpdParser();
    readCpdFindings(reportRoot, { projectRoot: root, testRoots: [], parse });
    const report = path.join(reportRoot, 'cpd.xml');
    writeFileSync(report, '<pmd-cpd/>'.padEnd(readFileSync(report, 'utf8').length));
    const clone = { first: { file: 'A.java', line: 17 }, second: { file: 'B.java', line: 17 } };

    expect(coveredByCpd([{ reportRoot }], root, parse)(clone)).toBe(true);
    expect(coveredByCpd([{ reportRoot }], root)(clone)).toBe(false);
  });

  it('names a failed run even when the caller has no main source roots', () => {
    const { root, reportRoot } = project('');
    rmSync(path.join(reportRoot, 'cpd.xml'));
    writeFileSync(path.join(reportRoot, 'cpd-failed.txt'), '1\nboom\n');

    const [finding] = readCpdFindings(reportRoot, {
      projectRoot: root,
      testRoots: ['src/test/java'],
      module: undefined,
    });

    expect(finding?.message).toBe(
      'No CPD duplicate report for this module, so duplicated code in src/test/java was not ' +
        'checked: PMD CPD exited with code 1 and wrote no report: boom',
    );
  });
});
