import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineStart } from '../../../../shared/engine/engine-run.mts';
import { NO_ENGINE_REASON } from '../../../../shared/engine/notices/engine-notices.mts';
import { ingestCheckstyle } from '../../ingest/formatting/checkstyle.mts';
import { checkstyleEnginePlanOf, checkstyleOnEngine } from './checkstyle-engine.mts';
import {
  javaReportWith,
  type JavaRun,
} from '../../../../shared/engine/report/test-support/written-report.mts';

import {
  ALL,
  GOOGLE_CHECKS,
  covered,
  namesOf,
  unformatted,
} from './test-support/google-checks.mts';

const projectWith = useTempProjects('nitpicker-checkstyle-engine-');

const CHECKSTYLE_NOTICE = {
  step: 'checkstyle',
  tool: 'checkstyle',
  label: 'Checkstyle',
  unchecked: "nitpicker's Checkstyle checks that run on the engine",
};
const PACKAGE = 'com.puppycrawl.tools.checkstyle.checks';
const METHOD_NAME = `${PACKAGE}.naming.MethodNameCheck`;
const MAGIC_NUMBER = `${PACKAGE}.coding.MagicNumberCheck`;
function setup(guards: readonly string[], config = covered(guards)) {
  const root = projectWith({});
  const binary = path.join(root, 'nitpicker-engine');
  writeFileSync(binary, '');
  const write = (name: string, text: string) => {
    const file = path.join(root, name);
    writeFileSync(file, text);
    return file;
  };
  const sources = ['A.java', 'B.java', 'C.java'].map((name) => write(name, 'class A {}\n'));
  return {
    plan: checkstyleEnginePlanOf({
      config: write('checkstyle.xml', config),
      bundled: write('google_checks.xml', GOOGLE_CHECKS),
      guards,
      files: write('files.txt', sources.join('\n')),
      engineReport: path.join(root, 'checkstyle-engine.xml'),
      left: path.join(root, 'left.txt'),
      leftConfig: path.join(root, 'checkstyle-left.xml'),
      version: '13.5.0',
    }),
    environment: { NITPICKER_ENGINE: binary },
    sources,
  };
}

function engineWriting(
  findings: NonNullable<JavaRun['findings']>,
  unparsed: readonly string[] = [],
) {
  const calls: (readonly string[])[] = [];
  const lists: string[] = [];
  const run: EngineStart = (argumentList) => {
    calls.push(argumentList);
    const files = readFileSync(String(argumentList[3]), 'utf8').split('\n').filter(Boolean);
    lists.push(files.join('\n'));
    const report = javaReportWith({ files: files.length, findings, unparsed });
    writeFileSync(String(argumentList[5]), JSON.stringify(report));
    return { status: 0, stdout: '', stderr: '' };
  };
  return { calls, lists, run };
}

function argumentAfter(flag: string, argumentList: readonly string[]): string {
  return String(argumentList[argumentList.indexOf(flag) + 1]);
}

function noticeIn({ engineReport }: { readonly engineReport: string }): unknown {
  const file = path.join(path.dirname(engineReport), 'engine-notice-checkstyle.json');
  return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : undefined;
}

const NOT_RUN =
  'nitpicker: the engine did not run the Checkstyle checks, and Checkstyle does not run them: ';

describe('checkstyleOnEngine', () => {
  it('writes the findings as a Checkstyle report and leaves files the engine could not parse to Checkstyle', () => {
    const { plan, environment, sources } = setup(['checkstyle-all.xml']);
    const [a = '', b = '', c = ''] = sources;
    const { calls, run } = engineWriting(
      [
        { file: a, rule: METHOD_NAME, line: 4, column: 3, message: 'm' },
        { file: a, rule: MAGIC_NUMBER, line: 2, column: 9, message: 'magic' },
        { file: b, rule: 'CheckstyleUnparsed', line: 1, column: 0, message: '' },
      ],
      [c],
    );
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual([b, c]);
    expect(calls).toEqual([
      [
        '--rules',
        'Checkstyle',
        '--files',
        `${plan.engineReport}.files.txt`,
        '--out',
        `${plan.engineReport}.json`,
      ],
    ]);
    expect(readFileSync(plan.left, 'utf8')).toBe([b, c].join('\n'));
    expect(existsSync(plan.leftConfig)).toBe(false);
    const xml = readFileSync(plan.engineReport, 'utf8');
    expect(ingestCheckstyle(xml, { root: path.dirname(a) }).findings).toEqual([
      {
        tool: 'checkstyle',
        rule: METHOD_NAME,
        path: 'A.java',
        identity: 'checkstyle:26b6daf294dd53b1',
        message: 'm',
        classification: 'enforceable',
        location: { line: 4, column: 3 },
      },
    ]);
    expect(existsSync(`${plan.engineReport}.json`)).toBe(false);
  });

  it('keeps the main-only checks for main sources', () => {
    const { plan, environment, sources } = setup(['checkstyle-all.xml', 'checkstyle-main.xml']);
    const { run } = engineWriting([
      { file: sources[0], rule: MAGIC_NUMBER, line: 2, column: 9, message: 'magic' },
    ]);
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual([]);
    const xml = readFileSync(plan.engineReport, 'utf8');
    expect(ingestCheckstyle(xml, { root: path.dirname(plan.files) }).findings).toHaveLength(1);
  });

  it('skips module descriptors like Checkstyle, sends files that are not UTF-8 or hold lone carriage returns to the engine', () => {
    const { plan, environment, sources } = setup(['checkstyle-all.xml']);
    const [a = '', b = '', c = ''] = sources;
    const descriptor = path.join(path.dirname(a), 'module-info.java');
    writeFileSync(descriptor, 'module m {}\n');
    writeFileSync(b, Buffer.from([0x63, 0xe9, 0x0a]));
    writeFileSync(c, 'class C {}\r');
    const prefixed = path.join(path.dirname(a), 'Xmodule-info.java');
    writeFileSync(prefixed, 'broken {{{\n');
    writeFileSync(plan.files, [a, b, c, descriptor, prefixed].join('\n'));
    const { lists, run } = engineWriting([]);
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual([]);
    expect(lists).toEqual([[a, b, c].join('\n')]);
    const report = readFileSync(plan.engineReport, 'utf8');
    expect(report).toContain(path.basename(a));
    expect(report).not.toContain('module-info');
  });

  it('answers a file with a byte-order mark with no rows, as Checkstyle aborts on it', () => {
    const { plan, environment, sources } = setup(['checkstyle-all.xml']);
    const [a = '', b = ''] = sources;
    writeFileSync(b, '\uFEFFclass B {}\n');
    writeFileSync(plan.files, [a, b].join('\n'));
    const { lists, run } = engineWriting([]);
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual([]);
    expect(lists).toEqual([a]);
    expect(readFileSync(plan.engineReport, 'utf8')).toContain(path.basename(b));
  });

  it('leaves Checkstyle a file with a byte-order mark and a tab when tabs are checked', () => {
    const { plan, environment, sources } = setup(ALL, unformatted(ALL, '4'));
    writeFileSync(plan.files, sources.slice(0, 2).join('\n'));
    const [a = '', b = ''] = sources;
    writeFileSync(a, '\uFEFFclass A {}\n');
    writeFileSync(b, '\uFEFFclass B {\n\tint a;\n}\n');
    const { lists, run } = engineWriting([]);
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual([b]);
    expect(lists).toEqual(['']);
    expect(readFileSync(plan.engineReport, 'utf8')).toContain(path.basename(a));
  });

  it('writes a failure notice and leaves Checkstyle nothing when the engine skipped a file', () => {
    const { plan, environment } = setup(['checkstyle-all.xml']);
    const run: EngineStart = (argumentList) => {
      writeFileSync(String(argumentList[5]), JSON.stringify(javaReportWith({ files: 2 })));
      return { status: 0, stdout: '', stderr: '' };
    };
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual([]);
    expect(readFileSync(plan.engineReport, 'utf8')).not.toContain('<file ');
    expect(noticeIn(plan)).toEqual({
      ...CHECKSTYLE_NOTICE,
      reason: 'the engine failed: the engine did not read every file',
      failed: true,
    });
  });

  it('leaves a configuration it does not cover to Checkstyle without calling the engine', () => {
    const { plan, environment } = setup(['checkstyle-all.xml'], '<module name="Checker"/>');
    const { calls, run } = engineWriting([]);
    expect(checkstyleOnEngine(plan, environment, { run })).toBeUndefined();
    expect(calls).toEqual([]);
    expect(existsSync(plan.left)).toBe(false);
  });

  it('writes a notice and leaves Checkstyle nothing when the engine is off or fails', () => {
    const { plan, environment } = setup(['checkstyle-all.xml']);
    expect(checkstyleOnEngine(plan, { NITPICKER_ENGINE: 'off' })).toEqual([]);
    expect(noticeIn(plan)).toEqual({
      ...CHECKSTYLE_NOTICE,
      reason: NO_ENGINE_REASON,
      failed: false,
    });
    expect(readFileSync(plan.left, 'utf8')).toBe('');
    const written: string[] = [];
    const failing: EngineStart = () => ({ status: 2, stdout: '', stderr: 'broken\n' });
    const log = { write: (text: string) => written.push(text) };
    expect(checkstyleOnEngine(plan, environment, { run: failing, log })).toEqual([]);
    expect(noticeIn(plan)).toEqual({
      ...CHECKSTYLE_NOTICE,
      reason: 'the engine failed: broken',
      failed: true,
    });
    expect(written).toEqual([
      'nitpicker: the engine did not run the Checkstyle checks, and Checkstyle does not run them: broken\n',
    ]);
    const { run } = engineWriting([]);
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual([]);
    expect(noticeIn(plan)).toBeUndefined();
  });

  it('sorts the findings of a file by line and column and reads a check named without a package', () => {
    const { plan, environment, sources } = setup(['checkstyle-all.xml']);
    const [a = ''] = sources;
    const { run } = engineWriting([
      { file: a, rule: 'MethodName', line: 4, column: 7, message: 'second' },
      { file: a, rule: METHOD_NAME, line: 4, column: 3, message: 'first' },
      { file: a, rule: METHOD_NAME, line: 1, message: 'no column' },
    ]);
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual([]);
    const xml = readFileSync(plan.engineReport, 'utf8');
    const findings = ingestCheckstyle(xml, { root: path.dirname(a) }).findings;
    expect(findings.map(({ message }) => message)).toEqual(['no column', 'first', 'second']);
  });

  it('writes a failure notice when the engine writes no report or names a file it was not given', () => {
    const { plan, environment } = setup(['checkstyle-all.xml']);
    const written: string[] = [];
    const log = { write: (text: string) => written.push(text) };
    const silent: EngineStart = () => ({ status: 0, stdout: '', stderr: '' });
    const other = path.join(path.dirname(plan.files), 'Other.java');
    const { run } = engineWriting([], [other]);
    expect(checkstyleOnEngine(plan, environment, { run: silent, log })).toEqual([]);
    expect(checkstyleOnEngine(plan, environment, { run, log })).toEqual([]);
    expect(written).toEqual([
      `${NOT_RUN}exit status 0\n`,
      `${NOT_RUN}the engine named a file it was not given: ${other}\n`,
    ]);
  });

  it('leaves everything to Checkstyle when the configuration is missing', () => {
    const { plan, environment } = setup(['checkstyle-all.xml']);
    const { calls, run } = engineWriting([]);
    const missing = { ...plan, config: `${plan.config}.missing` };
    expect(checkstyleOnEngine(missing, environment, { run })).toBeUndefined();
    expect(calls).toEqual([]);
  });

  it('of code no formatter lays out reports the layout checks too and leaves Checkstyle only the files it could not parse', () => {
    const { plan, environment, sources } = setup(ALL, unformatted(ALL, '4'));
    const [a = '', b = ''] = sources;
    const indentation = `${PACKAGE}.indentation.IndentationCheck`;
    const { calls, run } = engineWriting([
      { file: a, rule: METHOD_NAME, line: 4, column: 3, message: 'm' },
      { file: a, rule: indentation, line: 2, message: 'indent' },
      { file: a, rule: `${PACKAGE}.blocks.LeftCurlyCheck#LeftCurlyEol`, line: 3, message: 'end' },
      { file: a, rule: `${PACKAGE}.blocks.LeftCurlyCheck#LeftCurlyNl`, line: 5, message: 'own' },
      { file: b, rule: 'CheckstyleUnparsed', line: 1, column: 0, message: '' },
      { file: b, rule: 'CheckstyleUnparsed', line: 1, column: 0, message: '' },
    ]);
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual([b]);
    expect(calls.map(([, rules]) => rules)).toEqual(['Checkstyle,CheckstyleLayout4']);
    expect(readFileSync(plan.left, 'utf8')).toBe(b);
    expect(existsSync(plan.leftConfig)).toBe(false);
    const xml = readFileSync(plan.engineReport, 'utf8');
    const findings = ingestCheckstyle(xml, { root: path.dirname(a) }).findings;
    expect(findings.map(({ rule }) => rule)).toEqual([
      indentation,
      `${PACKAGE}.blocks.LeftCurlyCheck#LeftCurlyEol`,
      METHOD_NAME,
    ]);
  });

  describe('with a project configuration', () => {
    const SUPPRESSED =
      '<suppressions><suppress files="B[.]java" checks="MethodName"/></suppressions>';
    const FILTER_MODULE = `<module name="SuppressionFilter"><property name="file" value="\${config_loc}/suppressions.xml"/></module>`;
    function projectSetup(module = '', base = covered(ALL)) {
      const config = base.replace('<module name="TreeWalker">', `${FILTER_MODULE}$&${module}`);
      const { plan, ...rest } = setup(ALL, config);
      const configFolder = path.dirname(plan.config);
      const suppressions = path.join(configFolder, 'layout-suppressions.xml');
      writeFileSync(suppressions, '<suppressions/>');
      writeFileSync(path.join(configFolder, 'suppressions.xml'), SUPPRESSED);
      return { ...rest, plan: { ...plan, suppressions, configFolder } };
    }

    it('applies the suppression file to the engine findings and starts no Checkstyle', () => {
      const { plan, environment, sources } = projectSetup();
      const [a = '', b = ''] = sources;
      const { run } = engineWriting(
        [a, b].map((file) => ({ file, rule: METHOD_NAME, line: 4, column: 3, message: 'm' })),
      );
      expect(checkstyleOnEngine(plan, environment, { run })).toEqual([]);
      const xml = readFileSync(plan.engineReport, 'utf8');
      const { findings } = ingestCheckstyle(xml, { root: path.dirname(a) });
      expect(findings.map((finding) => finding.path)).toEqual(['A.java']);
    });

    it('leaves every file to Checkstyle with only the modules the engine lacks', () => {
      const { plan, environment, sources } = projectSetup('<module name="Mine"/>');
      const { run } = engineWriting([]);
      expect(checkstyleOnEngine(plan, environment, { run })).toEqual(sources);
      expect(namesOf(readFileSync(plan.leftConfig, 'utf8'))).toEqual(['Mine']);
    });

    it('answers the modules a project adds, each with its properties', () => {
      const { plan, environment } = projectSetup(
        '<module name="UnusedImports"/><module name="IllegalImport"><property name="illegalPkgs" value="a"/></module>',
      );
      let modules: unknown;
      const { calls, run } = engineWriting([]);
      const reading: EngineStart = (argumentList, options) => {
        modules = JSON.parse(
          readFileSync(argumentAfter('--checkstyle-modules', argumentList), 'utf8'),
        );
        return run(argumentList, options);
      };
      expect(checkstyleOnEngine(plan, environment, { run: reading })).toEqual([]);
      expect(calls.map(([, rules]) => rules)).toEqual(['Checkstyle,CheckstyleAdded']);
      expect(modules).toEqual([
        { name: 'UnusedImports', properties: {}, messages: {} },
        { name: 'IllegalImport', properties: { illegalPkgs: 'a' }, messages: {} },
      ]);
      const [call = []] = calls;
      expect(existsSync(argumentAfter('--checkstyle-modules', call))).toBe(false);
    });

    it('names no modules to the engine for a project that adds none it has', () => {
      const { plan, environment } = projectSetup('<module name="Mine"/>');
      const { calls, run } = engineWriting([]);
      checkstyleOnEngine(plan, environment, { run });
      expect(calls.map((call) => call.includes('--checkstyle-modules'))).toEqual([false]);
    });

    it('answers unused imports with the layout rule for code no formatter lays out, unless a project sets them', () => {
      const layout = unformatted(ALL, '4');
      const set =
        '<module name="UnusedImports"><property name="processJavadoc" value="false"/></module>';
      const answers = [layout, layout.replace('<module name="UnusedImports"/>', set)].map(
        (base) => {
          const { plan, environment } = projectSetup('', base);
          const { calls, run } = engineWriting([]);
          const files = checkstyleOnEngine(plan, environment, { run }) ?? [];
          const left = files.length === 0 ? [] : namesOf(readFileSync(plan.leftConfig, 'utf8'));
          return [calls.map(([, rules]) => rules), left];
        },
      );
      expect(answers).toEqual([
        [['Checkstyle,CheckstyleLayout4'], []],
        [['Checkstyle,CheckstyleLayout4'], ['UnusedImports']],
      ]);
    });

    it('answers the layout checks at the width of the project of code no formatter lays out', () => {
      const { plan, environment, sources } = projectSetup('', unformatted(ALL, '4'));
      const file = sources[0] ?? '';
      const brace = `${PACKAGE}.blocks.LeftCurlyCheck`;
      const { calls, run } = engineWriting([
        { file, rule: `${brace}#LeftCurlyEol`, line: 3, message: 'end' },
        { file, rule: `${brace}#LeftCurlyNl`, line: 5, message: 'own' },
      ]);
      writeFileSync(
        plan.suppressions,
        '<suppressions><suppress id="LeftCurlyNl" files="."/></suppressions>',
      );
      expect(checkstyleOnEngine(plan, environment, { run })).toEqual([]);
      expect(calls.map(([, rules]) => rules)).toEqual(['Checkstyle,CheckstyleLayout4']);
      const { findings } = ingestCheckstyle(readFileSync(plan.engineReport, 'utf8'), {
        root: path.dirname(file),
      });
      expect(findings.map(({ rule }) => rule)).toEqual([`${brace}#LeftCurlyEol`]);
    });

    it('leaves Checkstyle only the layout checks a project set otherwise', () => {
      const config = unformatted(ALL, '4').replace(
        'name="caseIndent" value="4"',
        'name="caseIndent" value="0"',
      );
      const { plan, environment, sources } = projectSetup('', config);
      const { run } = engineWriting([]);
      expect(checkstyleOnEngine(plan, environment, { run })).toEqual(sources);
      expect(namesOf(readFileSync(plan.leftConfig, 'utf8'))).toEqual(['Indentation']);
    });

    it('leaves the whole configuration to Checkstyle when the engine lacks a module and cannot read a file', () => {
      const { plan, environment, sources } = projectSetup('<module name="Mine"/>');
      const { run } = engineWriting([
        { file: sources[0] ?? '', rule: 'CheckstyleUnparsed', line: 1, column: 0, message: '' },
      ]);
      expect(checkstyleOnEngine(plan, environment, { run })).toBeUndefined();
      expect(existsSync(plan.leftConfig)).toBe(false);
    });

    it('leaves the whole configuration to Checkstyle and says so when the engine fails', () => {
      const { plan, environment } = projectSetup('<module name="Regexp"/>');
      const before = readdirSync(path.dirname(plan.config)).toSorted();
      const written: string[] = [];
      const run: EngineStart = () => ({ status: 2, stdout: '', stderr: 'broken\n' });
      const log = { write: (text: string) => written.push(text) };
      expect(checkstyleOnEngine(plan, environment, { run, log })).toBeUndefined();
      expect(written).toEqual([
        'nitpicker: the engine did not run the Checkstyle checks, and Checkstyle runs them all: broken\n',
      ]);
      expect(readdirSync(path.dirname(plan.config)).toSorted()).toEqual(before);
      expect(noticeIn(plan)).toBeUndefined();
    });

    it('leaves the whole configuration to Checkstyle without a notice when the engine is off', () => {
      const { plan } = projectSetup();
      expect(checkstyleOnEngine(plan, { NITPICKER_ENGINE: 'off' })).toBeUndefined();
      expect(existsSync(plan.leftConfig)).toBe(false);
      expect(noticeIn(plan)).toBeUndefined();
    });
  });
});
