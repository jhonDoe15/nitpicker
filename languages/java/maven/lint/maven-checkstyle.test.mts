import { chmodSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import { argumentFileTokens } from '../../builds/javac/javac-options.mts';
import { checkstyleXml, fileElements } from '../../builds/checkstyle/checkstyle-xml.mts';
import { runCheckstyle } from './maven-checkstyle.mts';

const projectWith = useTempProjects('nitpicker-maven-checkstyle-');
const VERSION = '13.5.0';
const GOOGLE_CHECKS = [
  '<module name="Checker">',
  '  <module name="TreeWalker">',
  '    <module name="GoogleNonConstantFieldName"/>',
  '    <module name="MethodName"><property name="format" value="^[a-z]$"/></module>',
  '    <module name="IllegalTokenText"><property name="format" value="x"/></module>',
  '    <module name="TodoComment"><property name="id" value="TodoFormat"/></module>',
  '  </module>',
  '</module>',
].join('\n');
const CHECKSTYLE_REPORT = [
  '<?xml version="1.0"?>',
  `<checkstyle version="${VERSION}">`,
  '<file name="B.java">',
  '</file>',
  '</checkstyle>',
  '',
].join('\n');

const BUNDLED: Record<string, string> = { 'google_checks.xml': GOOGLE_CHECKS };

type Ran = {
  readonly checked: string[][];
  readonly configs: string[];
  readonly commands: string[];
};

function engineAt(root: string, unparsed: string): string {
  const engine = path.join(root, 'engine.cjs');
  writeFileSync(
    engine,
    [
      `#!${process.execPath}`,
      "const fs = require('node:fs');",
      'const at = (flag) => process.argv[process.argv.indexOf(flag) + 1];',
      "const files = fs.readFileSync(at('--files'), 'utf8').split('\\n').filter(Boolean);",
      `const named = files.filter((file) => file.endsWith(${JSON.stringify(unparsed)}));`,
      "const handBacks = named.map((file) => ({ file, rules: ['*'], reason: 'unparsed' }));",
      "fs.writeFileSync(at('--out'), JSON.stringify({ schemaVersion: 1, files: files.length, findings: [], handBacks }));",
    ].join('\n'),
  );
  chmodSync(engine, 0o755);
  return engine;
}

function javaSpawn(ran: Ran, report = CHECKSTYLE_REPORT, status = 0): JavaSpawn {
  const { commands } = ran;
  return (command, args) => {
    commands.push(path.basename(command));
    if (args.includes('-version')) {
      return spawnResult({ status: 0, stderr: 'openjdk version "21.0.2" 2024-01-16' });
    }
    const tokens = argumentFileTokens(readFileSync(String(args[0]).slice(1), 'utf8'));
    writeFileSync(String(tokens[tokens.indexOf('-o') + 1]), report);
    ran.configs.push(String(tokens[tokens.indexOf('-c') + 1]));
    ran.checked.push(tokens.slice(tokens.indexOf('-o') + 2));
    return spawnResult({ status, stderr: 'Unable to parse suppressions.xml' });
  };
}

const OFFSETS = ['basicOffset', 'braceAdjustment', 'caseIndent', 'arrayInitIndent'].map(
  (name) => `<property name="${name}" value="2"/>`,
);
const INDENTED: Record<string, string> = {
  'google_checks.xml': GOOGLE_CHECKS.replace(
    '  </module>\n</module>',
    `<module name="Indentation">${OFFSETS.join('')}</module>$&`,
  ),
};
const PROJECT_CONFIG = [
  '<module name="Checker">',
  '  <module name="SuppressionFilter">',
  '    <property name="file" value="${config_loc}/suppressions.xml"/>',
  '  </module>',
  '</module>',
].join('\n');

function run(
  unparsed: string,
  jar = true,
  engine = true,
  entries = BUNDLED,
  style = {},
  own = false,
  report = CHECKSTYLE_REPORT,
  status = 0,
) {
  const basedir = projectWith({
    'config/checkstyle.xml': PROJECT_CONFIG,
    'config/suppressions.xml': '<suppressions/>',
    'src/main/java/A.java': 'class A {}\n',
    'src/main/java/B.java': 'class B {}\n',
  });
  const reportDir = path.join(basedir, 'report');
  const jarPath = path.join(basedir, `checkstyle-${VERSION}.jar`);
  if (jar) {
    writeFileSync(jarPath, zipOf(entries));
  }
  const tools = jar ? { checkstyle: [jarPath] } : {};
  const ran: Ran = { checked: [], configs: [], commands: [] };
  runCheckstyle({
    module: {
      basedir,
      outputDirectory: path.join(basedir, 'target/classes'),
      testOutputDirectory: path.join(basedir, 'target/test-classes'),
      sourceRoots: [path.join(basedir, 'src/main/java')],
      testSourceRoots: [],
      compiler: {},
    },
    reportDir,
    tools,
    configs: own ? { checkstyle: { project: path.join(basedir, 'config/checkstyle.xml') } } : {},
    pinned: { checkstyle: VERSION },
    style,
    spawn: javaSpawn(ran, report, status),
    environment: { NITPICKER_ENGINE: engine ? engineAt(basedir, unparsed) : 'off', PATH: '' },
  });
  const sources = ['A.java', 'B.java'].map((name) => path.join(basedir, 'src/main/java', name));
  return { ran, report: path.join(reportDir, 'checkstyle.xml'), sources };
}

const FILTER = 'SuppressionXpathSingleFilter';

describe('runCheckstyle', () => {
  it('keeps the engine report and runs no Checkstyle when the engine reads every file', () => {
    const { ran, report, sources } = run('none');

    expect(ran.checked).toEqual([]);
    expect(ran.commands).toEqual([]);
    expect(readFileSync(report, 'utf8')).toBe(checkstyleXml(VERSION, fileElements(sources, [])));
  });

  it('runs Checkstyle on the files the engine leaves and adds the engine files to its report', () => {
    const { ran, report, sources } = run('B.java');

    expect(ran.checked.map((files) => files.map((file) => path.basename(file)))).toEqual([
      ['B.java'],
    ]);
    expect(ran.configs.map((config) => path.basename(config))).toEqual(['checkstyle.xml']);
    const merged = readFileSync(report, 'utf8');
    const engineFile = fileElements(sources.slice(0, 1), []);
    expect(merged).toBe(CHECKSTYLE_REPORT.replace('</checkstyle>', `${engineFile}\n</checkstyle>`));
  });

  it('starts no Checkstyle for a project config whose modules the engine all has', () => {
    const { ran, report, sources } = run('none', true, true, INDENTED, {}, true);

    expect(ran.checked).toEqual([]);
    expect(readFileSync(report, 'utf8')).toBe(checkstyleXml(VERSION, fileElements(sources, [])));
  });

  it.each(['', '<?xml version="1.0"?>', '<checkstyle>'])(
    'keeps the config error when Checkstyle leaves an incomplete report %j',
    (report) => {
      expect(() => run('none', true, false, INDENTED, {}, true, report, 1)).toThrow(
        'Unable to parse suppressions.xml',
      );
    },
  );

  it('accepts a complete report when findings give Checkstyle a nonzero exit', () => {
    const { report } = run('none', true, false, INDENTED, {}, true, CHECKSTYLE_REPORT, 1);
    expect(readFileSync(report, 'utf8')).toBe(CHECKSTYLE_REPORT);
  });

  it('runs the whole project config in Checkstyle when the engine is off', () => {
    const { ran } = run('none', true, false, INDENTED, {}, true);

    expect(ran.configs.map((config) => path.basename(config))).toEqual(['checkstyle.xml']);
  });

  it('runs only the checks the engine does not answer under javaStyle none, over every file', () => {
    const { ran, report, sources } = run('none', true, true, BUNDLED, { javaStyle: 'none' });

    expect(ran.checked.map((files) => files.map((file) => path.basename(file)))).toEqual([
      ['A.java', 'B.java'],
    ]);
    expect(ran.configs.map((config) => path.basename(config))).toEqual(['checkstyle-left.xml']);
    const left = readFileSync(String(ran.configs[0]), 'utf8');
    expect([...left.matchAll(/<module name="([^"]+)"/gu)].map((match) => match[1])).toEqual([
      'Checker',
      'TreeWalker',
      FILTER,
      FILTER,
      FILTER,
      FILTER,
      FILTER,
      'UnusedImports',
      FILTER,
      FILTER,
      FILTER,
      FILTER,
      FILTER,
      FILTER,
      FILTER,
      FILTER,
      FILTER,
    ]);
    const engineFiles = fileElements(sources, []);
    expect(readFileSync(report, 'utf8')).toBe(
      CHECKSTYLE_REPORT.replace('</checkstyle>', `${engineFiles}\n</checkstyle>`),
    );
  });

  it('runs the full Checkstyle config over every file when the engine cannot read one under javaStyle none', () => {
    const { ran, report } = run('B.java', true, true, BUNDLED, { javaStyle: 'none' });

    expect(ran.checked.map((files) => files.map((file) => path.basename(file)))).toEqual([
      ['A.java', 'B.java'],
    ]);
    expect(ran.configs.map((config) => path.basename(config))).toEqual(['checkstyle.xml']);
    expect(readFileSync(report, 'utf8')).toBe(CHECKSTYLE_REPORT);
  });

  it('runs no Checkstyle and keeps an empty report when the engine is off', () => {
    const { ran, report } = run('none', true, false);

    expect(ran.checked).toEqual([]);
    expect(readFileSync(report, 'utf8')).not.toContain('<file ');
  });

  it('fails without a resolved Checkstyle jar to read the Google checks from', () => {
    expect(() => run('none', false)).toThrow('could not read google_checks.xml from undefined');
  });

  it('fails on a Checkstyle jar that holds no Google checks', () => {
    expect(() => run('none', true, true, { 'other.xml': '' })).toThrow(
      /could not read google_checks\.xml from .*checkstyle-13\.5\.0\.jar/u,
    );
  });
});

describe('the Checkstyle report of a module without sources', () => {
  it('is an empty report of the pinned version, without starting java', () => {
    const basedir = projectWith({ 'pom.xml': '<project/>' });
    const jarPath = path.join(basedir, `checkstyle-${VERSION}.jar`);
    writeFileSync(jarPath, zipOf(BUNDLED));
    const ran: Ran = { checked: [], configs: [], commands: [] };

    runCheckstyle({
      module: {
        basedir,
        outputDirectory: path.join(basedir, 'target/classes'),
        testOutputDirectory: path.join(basedir, 'target/test-classes'),
        sourceRoots: [path.join(basedir, 'src/main/java')],
        testSourceRoots: [],
        compiler: {},
      },
      reportDir: path.join(basedir, 'report'),
      tools: { checkstyle: [jarPath] },
      configs: {},
      pinned: { checkstyle: VERSION },
      style: {},
      spawn: javaSpawn(ran),
      environment: { NITPICKER_ENGINE: 'off', PATH: '' },
    });

    expect(readFileSync(path.join(basedir, 'report', 'checkstyle.xml'), 'utf8')).toBe(
      `<checkstyle version="${VERSION}"></checkstyle>`,
    );
    expect(ran.commands).toEqual([]);
  });
});
