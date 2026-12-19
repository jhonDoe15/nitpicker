import { chmodSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { runGradleFamilies } from './gradle-families.mts';

const projectWith = useTempProjects('nitpicker-gradle-families-');

const FAKE_ENGINE = [
  "const fs = require('node:fs');",
  'const [log, ...args] = process.argv.slice(2);',
  "const at = args.indexOf('java-module');",
  "const request = at < 0 ? undefined : JSON.parse(fs.readFileSync(args[at + 1], 'utf8'));",
  'const families = request === undefined ? [{ command: args[0], arguments: args }] : request.families;',
  "fs.appendFileSync(log, JSON.stringify({ families: families.map((f) => f.command) }) + '\\n');",
  'for (const family of families) {',
  '  const list = family.arguments;',
  '  const value = (flag) => list[list.indexOf(flag) + 1];',
  "  if (family.command === 'java-structure') {",
  "    fs.writeFileSync(value('--structure'), '[]\\n');",
  "    fs.writeFileSync(value('--classes'), '{}\\n');",
  "  } else if (family.command === 'cpd') {",
  "    fs.writeFileSync(value('--report'), '<pmd-cpd/>\\n');",
  '  }',
  '}',
  'if (request !== undefined) fs.writeFileSync(request.handBack, JSON.stringify({ families: [] }));',
].join('\n');

function fakeEngine(root: string): { readonly binary: string; readonly log: string } {
  const script = path.join(root, 'engine.cjs');
  const log = path.join(root, 'engine-calls.jsonl');
  writeFileSync(script, FAKE_ENGINE);
  const binary = path.join(root, 'nitpicker-engine');
  writeFileSync(binary, `#!/bin/sh\nexec "${process.execPath}" "${script}" "${log}" "$@"\n`);
  chmodSync(binary, 0o755);
  return { binary, log };
}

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

    const calls = readFileSync(log, 'utf8').trim().split('\n');
    expect(calls).toEqual([JSON.stringify({ families: ['java-structure', 'cpd'] })]);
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
    expect(readFileSync(path.join(report, 'cpd.xml'), 'utf8')).toContain('<pmd-cpd');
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

    expect(readFileSync(output, 'utf8')).toContain('TreeWalker');
    expect(existsSync(path.join(root, 'engine.xml'))).toBe(false);
    expect(JSON.parse(readFileSync(outcome, 'utf8'))).toEqual({ answered: ['checkstyleMain'] });
  });
});
