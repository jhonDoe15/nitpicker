import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { engineFamilyCalls, fakeEngine } from '../test-support/fake-module-engine.mts';
import { errorProneLayout, writeDemoSources } from '../test-support/errorprone-layout.mts';
import { PMD_RUN_RULESETS_LIST } from '../rulesets/pmd-guards.mts';
import { runGradleFamilies } from './gradle-families.mts';

const projectWith = useTempProjects('nitpicker-gradle-families-');

function written(file: string, value: unknown): string {
  writeFileSync(file, JSON.stringify(value));
  return file;
}

function projectFamilies() {
  const root = projectWith({ 'src/main/java/A.java': 'class A {}\n', 'report/keep': '' });
  const report = path.join(root, 'report');
  const structure = written(path.join(root, 'structure-plan.json'), {
    structure: path.join(report, 'structure.json'),
    classes: path.join(report, 'classes.json'),
    projectDir: root,
    roots: ['src/main/java'],
  });
  const cpd = written(path.join(root, 'cpd-plan.json'), {
    report: path.join(report, 'cpd.xml'),
    directories: [path.join(root, 'src/main/java')],
  });
  return { root, report, structure, cpd, outcome: path.join(root, 'outcome.json') };
}

describe('runGradleFamilies', () => {
  it('sends the structure and CPD calls of a project to one java-module process', () => {
    const { root, report, structure, cpd, outcome } = projectFamilies();
    const { binary, log } = fakeEngine(root);

    runGradleFamilies(
      {
        outcome,
        families: [
          { name: 'structure', kind: 'structure', plan: structure },
          { name: 'cpd', kind: 'cpd', plan: cpd },
        ],
      },
      { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] },
    );

    expect(engineFamilyCalls(log)).toStrictEqual([['java-structure', 'cpd']]);
    expect(readFileSync(path.join(report, 'structure.json'), 'utf8')).toBe('[]\n');
    expect(readFileSync(path.join(report, 'cpd.xml'), 'utf8')).toBe('<pmd-cpd/>\n');
    expect(JSON.parse(readFileSync(outcome, 'utf8'))).toEqual({ answered: ['structure', 'cpd'] });
  });

  it('leaves a family whose plan cannot be read to its own task, and answers the others', () => {
    const { root, report, cpd, outcome } = projectFamilies();
    const { binary } = fakeEngine(root);

    runGradleFamilies(
      {
        outcome,
        families: [
          { name: 'checkstyleMain', kind: 'checkstyle', plan: path.join(root, 'missing.json') },
          { name: 'cpd', kind: 'cpd', plan: cpd },
        ],
      },
      { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] },
    );

    expect(JSON.parse(readFileSync(outcome, 'utf8'))).toEqual({ answered: ['cpd'] });
    expect(existsSync(path.join(report, 'cpd.xml'))).toBe(true);
  });

  it('answers every family when the engine is off, with empty reports and a notice each', () => {
    const { report, structure, cpd, outcome } = projectFamilies();

    runGradleFamilies(
      {
        outcome,
        families: [
          { name: 'structure', kind: 'structure', plan: structure },
          { name: 'cpd', kind: 'cpd', plan: cpd },
        ],
      },
      { NITPICKER_ENGINE: 'off' },
    );

    expect(JSON.parse(readFileSync(outcome, 'utf8'))).toEqual({ answered: ['structure', 'cpd'] });
    expect(readFileSync(path.join(report, 'structure.json'), 'utf8')).toBe('[]');
    expect(readFileSync(path.join(report, 'cpd.xml'), 'utf8')).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8" standalone="no"?>',
        '<pmd-cpd xmlns="https://pmd-code.org/schema/cpd-report" version="1.0.0">',
        '</pmd-cpd>',
        '',
      ].join('\n'),
    );
    expect(existsSync(path.join(report, 'engine-notice-structure.json'))).toBe(true);
    expect(existsSync(path.join(report, 'engine-notice-cpd.json'))).toBe(true);
  });

  it('leaves a family of an unknown kind to its own task', () => {
    const { cpd, outcome } = projectFamilies();

    runGradleFamilies(
      { outcome, families: [{ name: 'other', kind: 'other', plan: cpd }] },
      { NITPICKER_ENGINE: 'off' },
    );

    expect(JSON.parse(readFileSync(outcome, 'utf8'))).toEqual({ answered: [] });
  });

  it('writes the Checkstyle guards config before the engine pass of a Checkstyle family', () => {
    const { root, outcome } = projectFamilies();
    const source = path.join(root, 'google.xml');
    writeFileSync(source, '<module name="Checker"><module name="TreeWalker"></module></module>\n');
    const output = path.join(root, 'guards.xml');
    const guards = written(path.join(root, 'guards-plan.json'), { source, output, files: [] });
    const plan = written(path.join(root, 'checkstyle-plan.json'), {
      config: output,
      bundled: path.join(root, 'missing-bundled.xml'),
      guards: [],
      files: path.join(root, 'files.txt'),
      engineReport: path.join(root, 'engine.xml'),
      left: path.join(root, 'left.txt'),
      leftConfig: path.join(root, 'left.xml'),
      version: '13.5.0',
    });

    runGradleFamilies(
      { outcome, families: [{ name: 'checkstyleMain', kind: 'checkstyle', plan, guards }] },
      { NITPICKER_ENGINE: 'off' },
    );

    expect(readFileSync(output, 'utf8')).toBe(
      [
        '<module name="Checker">',
        '  <property name="haltOnException" value="false"/><module name="TreeWalker">',
        '</module></module>',
        '',
      ].join('\n'),
    );
    expect(existsSync(path.join(root, 'engine.xml'))).toBe(false);
    expect(JSON.parse(readFileSync(outcome, 'utf8'))).toEqual({ answered: ['checkstyleMain'] });
  });

  it('answers an Error Prone family once every source set of it ran, and writes its rows', () => {
    const { root, cpd, outcome } = projectFamilies();
    const { binary, log } = fakeEngine(root);
    const { reportDir, javaHome, header } = errorProneLayout(root);
    const argumentFiles = ['main', 'test'].map((name) => {
      const source = path.join(root, `src/${name}/A.java`);
      writeDemoSources([source]);
      const file = path.join(reportDir, `${name}.args`);
      writeFileSync(file, [...header, '--sources', source, ''].join('\n'));
      return file;
    });
    const plan = written(path.join(root, 'errorprone-plan.json'), {
      reportDir,
      argumentFiles,
      javaHome,
    });

    runGradleFamilies(
      {
        outcome,
        families: [
          { name: 'cpd', kind: 'cpd', plan: cpd },
          { name: 'errorprone', kind: 'errorprone', plan },
        ],
      },
      { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] },
    );

    expect(JSON.parse(readFileSync(outcome, 'utf8'))).toEqual({ answered: ['cpd', 'errorprone'] });
    expect(readFileSync(path.join(reportDir, 'errorprone-engine.json'), 'utf8')).toBe('[]');
    expect(
      JSON.parse(readFileSync(path.join(reportDir, 'errorprone-plan.json'), 'utf8')),
    ).toHaveLength(2);
    expect(engineFamilyCalls(log).flat().toSorted()).toStrictEqual(['cpd', 'java', 'java']);
  });

  it('answers a PMD family with the rulesets PMD still runs, written for the PMD task', () => {
    const { root, report, outcome } = projectFamilies();
    const plan = written(path.join(root, 'pmd-plan.json'), {
      reportDir: report,
      testDirectories: [],
      compiler: { release: null, source: '11', target: '11', encoding: null, args: [] },
      engine: { rulesets: ['/project/pmd.xml'], sources: [path.join(root, 'src/main/java')] },
    });

    runGradleFamilies(
      { outcome, families: [{ name: 'pmd', kind: 'pmd', plan }] },
      { NITPICKER_ENGINE: 'off', NITPICKER_JAVA_CUSTOM_RULES: '' },
    );

    expect(JSON.parse(readFileSync(outcome, 'utf8'))).toEqual({ answered: ['pmd'] });
    expect(readFileSync(path.join(report, PMD_RUN_RULESETS_LIST), 'utf8').split(',')[0]).toBe(
      '/project/pmd.xml',
    );
  });

  it('answers a PMD family that has no engine plan without any engine call, and logs through the given log', () => {
    const { root, report, outcome } = projectFamilies();
    const plan = written(path.join(root, 'pmd-plan.json'), {
      reportDir: report,
      testDirectories: [],
      compiler: { release: null, source: '11', target: '11', encoding: null, args: [] },
    });
    const lines: string[] = [];

    runGradleFamilies(
      { outcome, families: [{ name: 'pmd', kind: 'pmd', plan }] },
      { NITPICKER_ENGINE: 'off' },
      { log: { write: (text) => lines.push(text) } },
    );

    expect(JSON.parse(readFileSync(outcome, 'utf8'))).toEqual({ answered: ['pmd'] });
    expect(lines).toEqual([]);
  });
});
