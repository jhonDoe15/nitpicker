import type { JavaManifest } from '../../../builds/typed/java-manifest.mts';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { branchFindings, coverageFindings } from './coverage-findings.mts';

const STRUCTURE = 'structure.json';

let root = '';

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'nitpicker-coverage-findings-'));
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('coverageFindings', () => {
  it('names the structure report that was cut off', () => {
    const file = path.join(root, STRUCTURE);
    writeFileSync(file, '[{"file":');
    const context = {
      projectRoot: root,
      reportRoot: root,
      reactorRoot: root,
      kotlin: false,
      quick: true,
      manifest: {},
      module: { moduleDir: '', modulePath: undefined },
      classLimits: {},
      featureLayout: { layout: undefined, modulePath: '' },
      sourceRoots: [],
      jacoco: '<report name="app"></report>',
    };

    expect(() => coverageFindings(context, { crapLimit: 9, structureSkipped: false })).toThrow(
      `Cannot read ${file} as JSON`,
    );
  });
});

function fieldsOf(findings: readonly unknown[]): unknown[][] {
  return findings.map((finding) =>
    ['rule', 'path', 'identity'].map((key) => fieldOf(finding, key)),
  );
}

describe('coverageFindings of reports that reach outside the run', () => {
  const report = '<report name="app"></report>';
  const context = (manifest: JavaManifest, extra: object = {}) => ({
    projectRoot: root,
    reportRoot: root,
    reactorRoot: root,
    kotlin: false,
    quick: false,
    manifest,
    module: { moduleDir: '', modulePath: undefined },
    classLimits: {},
    featureLayout: { layout: undefined, modulePath: '' },
    sourceRoots: ['src/main/java'],
    jacoco: report,
    ...extra,
  });
  const options = { crapLimit: 9, structureSkipped: false };

  it('reads no text for a function of a file the project does not have', () => {
    writeFileSync(
      path.join(root, STRUCTURE),
      JSON.stringify([
        {
          file: 'gone/A.java',
          name: 'A.f',
          signature: 'f()',
          startLine: 1,
          endLine: 2,
          complexity: 12,
        },
      ]),
    );

    const findings = coverageFindings(context({}, { quick: true }), options);

    expect(fieldsOf(findings)).toEqual([['crap-coverage-unknown', 'gone/A.java', 'function:f()']]);
  });

  it('reads no mutation report when the tests failed or mutation is off', () => {
    writeFileSync(path.join(root, STRUCTURE), '[]');
    mkdirSync(path.join(root, 'pit'));
    writeFileSync(path.join(root, 'pit/mutations.xml'), '<broken');

    expect([
      coverageFindings(context({ testsFailed: true }), options),
      coverageFindings(context({}, { mutationOff: true }), options),
    ]).toEqual([[], []]);
  });
});

describe('coverageFindings of a file outside its package folder', () => {
  const report = (covered: number) => `<report name="app"><package name="demo/app">
    <class name="demo/app/Calc" sourcefilename="Calc.java">
      <method name="run" desc="()I" line="3">
        <counter type="LINE" missed="${String(1 - covered)}" covered="${String(covered)}"/>
      </method>
    </class>
    <sourcefile name="Calc.java">
      <line nr="3" mi="0" ci="4" mb="1" cb="1"/>
      <counter type="LINE" missed="${String(1 - covered)}" covered="${String(covered)}"/>
    </sourcefile>
  </package></report>`;
  const calc = {
    file: 'tools/calc/Calc.java',
    name: 'Calc.run',
    signature: 'run()',
    start: 3,
    end: 3,
    complexity: 2,
  };
  const context = (jacoco: string) => ({
    projectRoot: root,
    reportRoot: root,
    reactorRoot: root,
    kotlin: false,
    quick: true,
    manifest: {},
    module: { moduleDir: '', modulePath: undefined },
    classLimits: {},
    featureLayout: { layout: undefined, modulePath: '' },
    sourceRoots: ['tools'],
    jacoco,
  });
  const options = { crapLimit: 9, structureSkipped: false };
  const rulesOf = (findings: readonly unknown[]): unknown[][] =>
    findings.map((finding) => ['rule', 'path'].map((key) => fieldOf(finding, key)));

  beforeEach(() => {
    mkdirSync(path.join(root, 'tools/calc'), { recursive: true });
    writeFileSync(
      path.join(root, calc.file),
      'package demo.app;\nclass Calc {\n  int run() { return Math.random() > 0.5 ? 1 : 2; }\n}\n',
    );
    writeFileSync(path.join(root, STRUCTURE), JSON.stringify([calc]));
  });

  it('reads the coverage of its methods and lines', () => {
    const covered = rulesOf(coverageFindings(context(report(1)), options));
    const missed = rulesOf(coverageFindings(context(report(0)), options));

    expect(covered).toEqual([['line-coverage', calc.file]]);
    expect(missed).toEqual([
      ['line-coverage', calc.file],
      ['uncovered-method', calc.file],
    ]);
  });

  it('checks its branches', () => {
    expect(rulesOf(branchFindings(context(report(1)), report(1)))).toEqual([
      ['changed-branch-coverage', calc.file],
    ]);
  });

  it('gives a copy of a class no coverage of the file in the package folder', () => {
    mkdirSync(path.join(root, 'tools/demo/app'), { recursive: true });
    cpSync(path.join(root, calc.file), path.join(root, 'tools/demo/app/Calc.java'));

    expect(rulesOf(coverageFindings(context(report(1)), options))).toEqual([
      ['line-coverage', 'tools/demo/app/Calc.java'],
      ['crap-coverage-unknown', calc.file],
    ]);
  });

  it('still reports a file whose class is not in the report', () => {
    const empty = '<report name="app"></report>';

    expect(rulesOf(coverageFindings(context(empty), options))).toEqual([
      ['crap-coverage-unknown', calc.file],
    ]);
  });

  it('takes the lines its folder names when the file states no package', () => {
    writeFileSync(path.join(root, calc.file), 'class Calc {\n  int limit =\n    1;\n}\n');
    writeFileSync(
      path.join(root, STRUCTURE),
      JSON.stringify([{ ...calc, name: 'Calc.limit', initializer: true }]),
    );
    const lines = report(0)
      .replaceAll('demo/app', 'calc')
      .replace(/<method[^]*<\/method>/u, '');

    expect(rulesOf(coverageFindings(context(lines), { ...options, crapLimit: 2 }))).toEqual([
      ['line-coverage', calc.file],
      ['crap-score-limit', calc.file],
    ]);
  });

  it('does not take the coverage of the class that its folder names', () => {
    const [head = '', tail = ''] = report(1).split('<report name="app">');
    const other = report(0).replaceAll('demo/app', 'calc').replace('<report name="app">', '');
    const both = `${head}<report name="app">${other.replace('</report>', '')}${tail}`;

    const low = { ...options, crapLimit: 5 };
    const crap = (jacoco: string) =>
      rulesOf(coverageFindings(context(jacoco), low)).filter(
        ([rule]) => rule === 'crap-score-limit',
      );

    expect(crap(both)).toEqual([]);
    expect(crap(report(0))).toEqual([['crap-score-limit', calc.file]]);
  });
});
