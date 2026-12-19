import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { engineFamilyCalls, fakeEngine } from '../test-support/fake-module-engine.mts';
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
});
