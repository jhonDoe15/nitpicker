import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineStart } from '../../../../shared/engine/engine-run.mts';
import { NO_ENGINE_REASON } from '../../../../shared/engine/notices/engine-notices.mts';
import { ingestCheckstyle } from '../../ingest/formatting/checkstyle.mts';
import { unformattedCheckstyle } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';
import {
  checkModules,
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  withGuardChecks,
} from './checkstyle-config.mts';
import {
  checkstyleEnginePlanOf,
  checkstyleOnEngine,
  checkstyleShare,
} from './checkstyle-engine.mts';
import {
  javaReportWith,
  type JavaRun,
} from '../../../../shared/engine/report/test-support/written-report.mts';

const projectWith = useTempProjects('nitpicker-checkstyle-engine-');

const GOOGLE_CHECKS = [
  '<module name="Checker">',
  '  <module name="FileTabCharacter"/>',
  '  <module name="TreeWalker">',
  '    <module name="GoogleNonConstantFieldName"/>',
  '    <module name="MethodName"><property name="format" value="^[a-z]$"/></module>',
  '    <module name="IllegalTokenText"><property name="format" value="x"/></module>',
  '    <module name="TodoComment"><property name="id" value="TodoFormat"/></module>',
  '    <module name="WhitespaceAround"/>',
  '    <module name="LeftCurly"/>',
  '    <module name="LeftCurly"><property name="id" value="LeftCurlyNl"/></module>',
  '    <module name="Indentation"><property name="basicOffset" value="2"/>' +
    '<property name="braceAdjustment" value="2"/><property name="caseIndent" value="2"/>' +
    '<property name="arrayInitIndent" value="2"/></module>',
  '  </module>',
  '</module>',
].join('\n');
const CHECKSTYLE_NOTICE = {
  step: 'checkstyle',
  tool: 'checkstyle',
  label: 'Checkstyle',
  unchecked: "nitpicker's Checkstyle checks that run on the engine",
};
const PACKAGE = 'com.puppycrawl.tools.checkstyle.checks';
const METHOD_NAME = `${PACKAGE}.naming.MethodNameCheck`;
const MAGIC_NUMBER = `${PACKAGE}.coding.MagicNumberCheck`;
const ALL = ['checkstyle-all.xml'];
const LAYOUT = ['LeftCurly', 'LeftCurly', 'UnusedImports', 'WhitespaceAround'];
const FILTER = 'SuppressionXpathSingleFilter';
const FILTERS = Array.from({ length: 10 }, () => FILTER);
const SPACED = ['FileTabCharacter', 'Indentation', ...LAYOUT];
const SPLITS: readonly (readonly [string, string | undefined, readonly string[]])[] = [
  ['the bundled two spaces', undefined, SPACED],
  ['four spaces', '4', SPACED],
  ['tabs', 'tab', LAYOUT],
];

function covered(guards: readonly string[]): string {
  return withGuardChecks(
    reportingCheckstyleConfig(nitpickerCheckstyleConfig(GOOGLE_CHECKS), 'formatted'),
    guards,
  );
}

function unformatted(guards: readonly string[], indentation?: string): string {
  return withGuardChecks(
    reportingCheckstyleConfig(
      unformattedCheckstyle(nitpickerCheckstyleConfig(GOOGLE_CHECKS), indentation),
      'unformatted',
    ),
    guards,
  );
}

function namesOf(config: string | undefined): string[] {
  return checkModules(config ?? '')
    .map((module) => /name="([^"]+)"/u.exec(module)?.[1] ?? '')
    .toSorted();
}

function moduleNames(config: string | undefined): string[] {
  return [...(config ?? '').matchAll(/<module name="([^"]+)"/gu)].map((match) => match[1] ?? '');
}

function basicOffsetsOf(config: string | undefined): string[] {
  return [...(config ?? '').matchAll(/<property name="basicOffset" value="([^"]+)"/gu)].map(
    (match) => match[1] ?? '',
  );
}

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

function noticeIn({ engineReport }: { readonly engineReport: string }): unknown {
  const file = path.join(path.dirname(engineReport), 'engine-notice-checkstyle.json');
  return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : undefined;
}

const NOT_RUN =
  'nitpicker: the engine did not run the Checkstyle checks, and Checkstyle does not run them: ';

describe('checkstyleShare', () => {
  it('gives the engine the whole configuration a Java run writes for main and test sources', () => {
    const main = [...ALL, 'checkstyle-main.xml'];
    expect(checkstyleShare({ config: covered(ALL), bundled: GOOGLE_CHECKS, guards: ALL })).toEqual({
      engine: covered(ALL),
      checkstyle: undefined,
    });
    expect(
      checkstyleShare({ config: covered(main), bundled: GOOGLE_CHECKS, guards: main })?.checkstyle,
    ).toBeUndefined();
  });

  for (const [label, indentation, left] of SPLITS) {
    it(`splits a javaStyle none configuration indented with ${label}: the engine takes the formatted checks`, () => {
      const config = unformatted(ALL, indentation);
      const share = checkstyleShare({ config, bundled: GOOGLE_CHECKS, guards: ALL });
      expect(namesOf(share?.engine)).toEqual(namesOf(covered(ALL)));
      expect(namesOf(share?.checkstyle)).toEqual(left.toSorted());
      expect(namesOf(share?.engine).length + left.length).toBe(namesOf(config).length);
      expect(moduleNames(share?.checkstyle).toSorted()).toEqual(
        [...left, 'Checker', 'TreeWalker', ...FILTERS].toSorted(),
      );
    });
  }

  it('keeps the measured indentation in the configuration Checkstyle runs', () => {
    expect(
      basicOffsetsOf(
        checkstyleShare({ config: unformatted(ALL, '4'), bundled: GOOGLE_CHECKS, guards: ALL })
          ?.checkstyle,
      ),
    ).toEqual(['4']);
  });

  it('does not split a javaStyle none configuration a project changed', () => {
    const changed = unformatted(ALL).replace('<module name="TreeWalker">', '$&<module name="X"/>');
    expect(
      checkstyleShare({ config: changed, bundled: GOOGLE_CHECKS, guards: ALL }),
    ).toBeUndefined();
  });

  it('covers the configuration of a Spring Java Format project, which drops two Javadoc layout checks', () => {
    const google = GOOGLE_CHECKS.replace(
      '<module name="TreeWalker">',
      '$&<module name="JavadocParagraph"/><module name="RequireEmptyLineBeforeBlockTagGroup"/>',
    );
    const guards = ['checkstyle-all.xml'];
    const spring = withGuardChecks(
      reportingCheckstyleConfig(nitpickerCheckstyleConfig(google), 'spring'),
      guards,
    );
    expect(spring).not.toContain('JavadocParagraph');
    expect(checkstyleShare({ config: spring, bundled: google, guards })).toEqual({
      engine: spring,
      checkstyle: undefined,
    });
  });

  it('does not cover a configuration with any other module or property', () => {
    const guards = ['checkstyle-all.xml'];
    const changed = covered(guards).replace('<module name="TreeWalker">', '$&<module name="X"/>');
    const main = ['checkstyle-main.xml'];
    expect(checkstyleShare({ config: changed, bundled: GOOGLE_CHECKS, guards })).toBeUndefined();
    expect(
      checkstyleShare({ config: covered(guards), bundled: GOOGLE_CHECKS, guards: main }),
    ).toBeUndefined();
  });
});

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

  it('under javaStyle none leaves Checkstyle the project checks on every file when the engine is off', () => {
    const config = unformatted(ALL);
    const { plan, sources } = setup(ALL, config);
    expect(checkstyleOnEngine(plan, { NITPICKER_ENGINE: 'off' })).toEqual(sources);
    expect(readFileSync(plan.leftConfig, 'utf8')).toBe(
      checkstyleShare({ config, bundled: GOOGLE_CHECKS, guards: ALL })?.checkstyle,
    );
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

  it('under javaStyle none reports the engine checks and leaves every file to Checkstyle with only the rest', () => {
    const config = unformatted(ALL);
    const { plan, environment, sources } = setup(ALL, config);
    const [a = ''] = sources;
    const { run } = engineWriting([
      { file: a, rule: METHOD_NAME, line: 4, column: 3, message: 'm' },
      { file: a, rule: `${PACKAGE}.indentation.IndentationCheck`, line: 2, message: 'indent' },
    ]);
    expect(checkstyleOnEngine(plan, environment, { run })).toEqual(sources);
    expect(readFileSync(plan.left, 'utf8')).toBe(sources.join('\n'));
    expect(readFileSync(plan.leftConfig, 'utf8')).toBe(
      checkstyleShare({ config, bundled: GOOGLE_CHECKS, guards: ALL })?.checkstyle,
    );
    const xml = readFileSync(plan.engineReport, 'utf8');
    const findings = ingestCheckstyle(xml, { root: path.dirname(a) }).findings;
    expect(findings.map(({ rule }) => rule)).toEqual([METHOD_NAME]);
  });

  it('leaves a javaStyle none run to Checkstyle whole when the engine could not parse a file', () => {
    const { plan, environment, sources } = setup(ALL, unformatted(ALL));
    const [, b = ''] = sources;
    const { run } = engineWriting([], [b]);
    expect(checkstyleOnEngine(plan, environment, { run })).toBeUndefined();
    expect(existsSync(plan.leftConfig)).toBe(false);
    expect(existsSync(plan.engineReport)).toBe(false);
    expect(noticeIn(plan)).toBeUndefined();
  });

  describe('with a project configuration', () => {
    const SUPPRESSED =
      '<suppressions><suppress files="B[.]java" checks="MethodName"/></suppressions>';
    const FILTER_MODULE = `<module name="SuppressionFilter"><property name="file" value="\${config_loc}/suppressions.xml"/></module>`;
    function projectSetup(module = '') {
      const config = covered(ALL).replace(
        '<module name="TreeWalker">',
        `${FILTER_MODULE}$&${module}`,
      );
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

    it('leaves the whole configuration to Checkstyle and says so when the engine fails', () => {
      const { plan, environment } = projectSetup();
      const written: string[] = [];
      const run: EngineStart = () => ({ status: 2, stdout: '', stderr: 'broken\n' });
      const log = { write: (text: string) => written.push(text) };
      expect(checkstyleOnEngine(plan, environment, { run, log })).toBeUndefined();
      expect(written).toEqual([
        'nitpicker: the engine did not run the Checkstyle checks, and Checkstyle runs them all: broken\n',
      ]);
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
