import { chmodSync, existsSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { zipOf } from '../../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { runEngineFamilies } from './engine-families.mts';
import { javaCommand } from '../../maven-command.mts';

const projectWith = useTempProjects('nitpicker-engine-families-');
const VERSION = '13.5.0';
const GOOGLE_CHECKS = [
  '<module name="Checker">',
  '  <module name="TreeWalker">',
  '    <module name="GoogleNonConstantFieldName"/>',
  '    <module name="MethodName"><property name="format" value="^[a-z]$"/></module>',
  '    <module name="TodoComment"><property name="id" value="TodoFormat"/></module>',
  '  </module>',
  '</module>',
].join('\n');

const FAKE_ENGINE = [
  "const fs = require('node:fs');",
  'const [log, ...args] = process.argv.slice(2);',
  "const at = args.indexOf('java-module');",
  "const request = at < 0 ? undefined : JSON.parse(fs.readFileSync(args[at + 1], 'utf8'));",
  'const families = request === undefined ? [{ command: args[0], arguments: args }] : request.families;',
  "fs.appendFileSync(log, JSON.stringify({ args, families: families.map((f) => f.command) }) + '\\n');",
  'for (const family of families) {',
  '  const list = family.arguments;',
  '  const value = (flag) => list[list.indexOf(flag) + 1];',
  "  if (family.command === 'java-structure') {",
  "    fs.writeFileSync(value('--structure'), '[]\\n');",
  "    fs.writeFileSync(value('--classes'), '{}\\n');",
  "  } else if (family.command === 'spring-arch') {",
  "    fs.writeFileSync(list[1], '[]\\n');",
  "  } else if (family.command === 'cpd') {",
  "    fs.writeFileSync(value('--report'), '<pmd-cpd/>\\n');",
  '  } else {',
  "    const files = fs.readFileSync(value('--files'), 'utf8').split('\\n').filter(Boolean);",
  "    fs.writeFileSync(value('--out'), JSON.stringify({ files: files.length, findings: [], syntaxErrorFiles: [] }));",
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

function moduleProject(files: Readonly<Record<string, string>> = {}) {
  const basedir = projectWith({
    'src/main/java/A.java': 'class A {}\n',
    'src/main/java/B.java': 'class B {}\n',
    'report/keep': '',
    ...files,
  });
  const jar = path.join(basedir, `checkstyle-${VERSION}.jar`);
  writeFileSync(jar, zipOf({ 'google_checks.xml': GOOGLE_CHECKS }));
  const module = {
    coordinates: 'g:a:1',
    packaging: 'jar',
    basedir,
    buildDirectory: path.join(basedir, 'target'),
    outputDirectory: path.join(basedir, 'target/classes'),
    testOutputDirectory: path.join(basedir, 'target/test-classes'),
    sourceRoots: [path.join(basedir, 'src/main/java')],
    testSourceRoots: [path.join(basedir, 'src/test/java')],
    compiler: {},
  };
  return { basedir, module, jar, reportDir: path.join(basedir, 'report') };
}

describe('runEngineFamilies', () => {
  it('sends the engine calls of structure, CPD and Checkstyle to one java-module process', () => {
    const { basedir, module, jar, reportDir } = moduleProject();
    const { binary, log } = fakeEngine(basedir);
    const environment = { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] };
    const base = { module, reportDir, tools: { checkstyle: [jar] }, configs: {}, environment };

    runEngineFamilies({
      structure: base,
      checkstyle: { ...base, pinned: { checkstyle: VERSION }, style: {} },
      checks: { ...base, coverageModule: module },
    });

    const calls = readFileSync(log, 'utf8')
      .trim()
      .split('\n')
      .map((line): unknown => JSON.parse(line));
    expect(calls).toHaveLength(1);
    expect(calls[0]).toMatchObject({ families: ['java-structure', 'cpd', 'java'] });
    expect(readFileSync(path.join(reportDir, 'structure.json'), 'utf8')).toBe('[]\n');
    expect(readFileSync(path.join(reportDir, 'cpd.xml'), 'utf8')).toBe('<pmd-cpd/>\n');
    expect(readFileSync(path.join(reportDir, 'structure-engine-log.txt'), 'utf8')).toBe(
      'the engine wrote these reports\n',
    );
    expect(readFileSync(path.join(reportDir, 'checkstyle.xml'), 'utf8')).toContain(
      path.join(basedir, 'src/main/java/A.java'),
    );
    expect(existsSync(path.join(reportDir, 'checkstyle-test.xml'))).toBe(false);
  });

  it('runs the test Checkstyle pass after the main one, and the Spring rules beside the process', () => {
    const { basedir, module, jar, reportDir } = moduleProject({
      'src/test/java/T.java': 'class T {}\n',
    });
    const { binary, log } = fakeEngine(basedir);
    const javaHome = path.dirname(path.dirname(realpathSync(javaCommand('java'))));
    const environment = {
      NITPICKER_ENGINE: binary,
      PATH: process.env['PATH'],
      JAVA_HOME: javaHome,
    };
    const base = { module, reportDir, tools: { checkstyle: [jar] }, configs: {}, environment };

    runEngineFamilies({
      structure: base,
      checkstyle: { ...base, pinned: { checkstyle: VERSION }, style: {} },
      checks: { ...base, coverageModule: module, springArch: true },
    });

    const calls = readFileSync(log, 'utf8')
      .trim()
      .split('\n')
      .map((line): unknown => JSON.parse(line));
    const beside = calls.filter((call) => JSON.stringify(call).includes('"spring-arch"'));
    expect(beside).toMatchObject([{ families: ['spring-arch'] }]);
    expect(calls.filter((call) => !beside.includes(call))).toMatchObject([
      { families: ['java-structure', 'cpd', 'java'] },
      { families: ['--rules'] },
    ]);
    expect(readFileSync(path.join(reportDir, 'spring-arch.json'), 'utf8')).toBe('[]\n');
    expect(readFileSync(path.join(reportDir, 'checkstyle-test.xml'), 'utf8')).toContain(
      path.join(basedir, 'src/test/java/T.java'),
    );
  });

  it('fails once every family ran, with the first failure', () => {
    const { basedir, module, reportDir } = moduleProject();
    const { binary } = fakeEngine(basedir);
    const environment = { NITPICKER_ENGINE: binary, PATH: process.env['PATH'] };
    const base = { module, reportDir, tools: {}, configs: {}, environment };

    expect(() => {
      runEngineFamilies({
        structure: base,
        checkstyle: { ...base, pinned: { checkstyle: VERSION }, style: {} },
        checks: { ...base, coverageModule: module },
      });
    }).toThrow('could not read google_checks.xml');
    expect(readFileSync(path.join(reportDir, 'structure.json'), 'utf8')).toBe('[]\n');
    expect(readFileSync(path.join(reportDir, 'cpd.xml'), 'utf8')).toBe('<pmd-cpd/>\n');
  });
});
