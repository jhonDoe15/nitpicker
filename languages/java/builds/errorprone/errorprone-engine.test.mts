import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import {
  diagnosticsOf,
  ENGINE_REPORT,
  positionIn,
  withEngineDiagnostics,
} from './engine-diagnostics.mts';
import {
  argumentFilesToCompile,
  errorPronePlanOf,
  errorProneOnEngine,
  javaHomeOf,
  type ErrorProneEnginePlan,
} from './errorprone-engine.mts';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { ENGINE_CHECKS, NULL_AWAY } from './engine-checks.mts';
import { ENABLED_CHECKS, IMMUTABLE } from './skip/runner-checks.mts';
import { QUIET_AT_SUGGESTION } from './options/check-levels.mts';

import { engineWriting, type Started } from '../test-support/engine-writing.mts';
import { flagValue, runSetting } from '../test-support/engine-flags.mts';

const projectWith = useTempProjects('nitpicker-errorprone-engine-');
const LEFT = ENABLED_CHECKS.filter(
  (check) => !ENGINE_CHECKS.includes(check) && check !== IMMUTABLE,
);
const IMMUTABLE_NAMED = [IMMUTABLE, 'ImmutableAnnotationChecker', 'ImmutableEnumChecker'];
// Plugin checks that are quiet at the default level never run on the engine.
const ON_ENGINE = ENGINE_CHECKS.filter(
  (check) => !(IMMUTABLE_NAMED.includes(check) || QUIET_AT_SUGGESTION.includes(check)),
);

type Setup = {
  readonly plan: ErrorProneEnginePlan;
  readonly environment: Record<string, string>;
  readonly source: string;
  readonly generated: string;
  readonly argumentFile: string;
};

function setup(...lines: readonly string[]): Setup {
  const root = projectWith({});
  const reportDir = path.join(root, 'report');
  const javaHome = path.join(root, 'jdk');
  const own = path.join(root, 'classes');
  const source = path.join(root, 'src/demo/A.java');
  const generated = path.join(root, 'gen/demo/B.java');
  for (const directory of [reportDir, path.join(javaHome, 'jmods'), path.join(own, 'demo')]) {
    mkdirSync(directory, { recursive: true });
  }
  writeFileSync(path.join(own, 'demo/A.class'), '');
  for (const file of [source, generated]) {
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, 'package demo;\nclass A {\n\tvoid run() { System.out.println(); }\n}\n');
  }
  const argumentFile = path.join(reportDir, 'main.args');
  writeFileSync(
    argumentFile,
    [
      ...['-classpath', '/lib.jar', '-processorpath', '', `--own-classes=${own}`, '--release=17'],
      ...['--skip-generated', `--generated-root=${path.join(root, 'gen')}`, ...lines],
      ...['--sources', source, generated, ''],
    ].join('\n'),
  );
  return {
    plan: { reportDir, argumentFiles: [argumentFile], javaHome },
    environment: { NITPICKER_ENGINE: process.execPath },
    source,
    generated,
    argumentFile,
  };
}

function planRecordsOf(plan: ErrorProneEnginePlan): unknown {
  return parseJson(readFileSync(path.join(plan.reportDir, 'errorprone-plan.json'), 'utf8'));
}

function rowIn(file: string, rule: string) {
  return { file, rule, line: 3, column: 24, message: `[${rule}] found` };
}

function mayReportIn(file: string, checks = '') {
  return { file, rule: '_MayReport', line: 1, column: 1, message: checks };
}

function startedWith(...lines: readonly string[]) {
  const { plan, environment } = setup(...lines);
  const started: Started[] = [];
  errorProneOnEngine(plan, environment, { run: engineWriting({ findings: [] }, started) });
  return { plan, argumentList: started[0]?.argumentList ?? [] };
}

describe('errorProneOnEngine', () => {
  it('runs its checks on the engine, reports them like Error Prone and switches them off there', () => {
    const { plan, environment, source, generated, argumentFile } = setup();
    const started: Started[] = [];
    const findings = [
      rowIn(source, 'SystemOut'),
      rowIn(generated, NULL_AWAY),
      rowIn(source, 'Other'),
      mayReportIn(source),
      mayReportIn(generated),
    ];

    errorProneOnEngine(plan, environment, { run: engineWriting({ findings }, started) });

    expect(parseJson(readFileSync(path.join(plan.reportDir, ENGINE_REPORT), 'utf8'))).toStrictEqual(
      [
        {
          file: source,
          line: 3,
          endLine: 3,
          column: 24,
          position: 40,
          kind: 'WARNING',
          message: '[SystemOut] found',
          classAnnotations: [],
        },
      ],
    );
    const [{ argumentList, environment: passed } = { argumentList: [], environment: {} }] = started;
    expect(argumentList).toStrictEqual([
      ...['--files', `${argumentFile}.engine-sources.txt`, '--rules', '_ErrorProne'],
      ...['--classpath', `${argumentFile}.engine-classpath.txt`, '--release', '17'],
      ...['--run', `${argumentFile}.engine-run.json`, '--nullaway-packages', 'demo'],
      ...['--jdk', plan.javaHome],
      ...['--out', `${argumentFile}.engine-report.json`],
    ]);
    expect(readFileSync(`${argumentFile}.engine-classpath.txt`, 'utf8').split('\n')[0]).toBe(
      '/lib.jar',
    );
    expect(passed).toStrictEqual(environment);
    expect(runSetting(argumentList, 'errorprone-only')).toBe(ON_ENGINE.join(','));
    expect(runSetting(argumentList, 'errorprone-may-report')).toBe(LEFT.join(','));
    const lines = readFileSync(argumentFile, 'utf8').split('\n');
    expect(lines.slice(lines.indexOf('--sources'))).toStrictEqual(['--sources', '']);
    expect(lines.filter((line) => line.startsWith('--errorprone-flag='))).toStrictEqual([]);
    expect(argumentFilesToCompile(plan.argumentFiles)).toStrictEqual([]);
    expect(planRecordsOf(plan)).toStrictEqual([
      {
        set: 'main',
        plan: 'none',
        reason: 'the engine ran every check that can report there',
        files: 0,
        of: 2,
        checks: [],
      },
    ]);
  });

  it('runs a Lombok set with --lombok and its class folders, without the rewrite audit, and checks rewritten files', () => {
    const { plan, environment, source, generated, argumentFile } = setup();
    const root = path.dirname(plan.reportDir);
    const jar = path.join(root, 'lombok.jar');
    writeFileSync(
      jar,
      zipOf({
        'META-INF/MANIFEST.MF': 'Manifest-Version: 1.0\r\nLombok-Version: 1.18.46\r\n',
        'META-INF/services/javax.annotation.processing.Processor':
          'lombok.launch.AnnotationProcessorHider$AnnotationProcessor\n',
      }),
    );
    mkdirSync(path.join(root, 'gen'), { recursive: true });
    writeFileSync(
      argumentFile,
      readFileSync(argumentFile, 'utf8')
        .replace('-processorpath\n\n', `-processorpath\n${jar}\n`)
        .replace(
          '--skip-generated',
          `--processor-output=${path.join(root, 'gen')}\n--skip-generated`,
        ),
    );
    const started: Started[] = [];
    const written: string[] = [];
    const findings = [
      rowIn(source, 'SystemOut'),
      { file: source, rule: '_LombokRewrite', line: 1, column: 1, message: 'ExtensionMethod' },
      mayReportIn(source),
      mayReportIn(generated),
    ];

    errorProneOnEngine(plan, environment, {
      run: engineWriting({ findings }, started),
      log: { write: (text: string) => written.push(text) },
    });

    const argumentList = started[0]?.argumentList ?? [];
    const classes = `${argumentFile}.engine-classes.txt`;
    expect(
      argumentList.slice(argumentList.indexOf('--lombok'), argumentList.indexOf('--lombok') + 3),
    ).toStrictEqual(['--lombok', '--classes', classes]);
    expect(readFileSync(classes, 'utf8')).toBe(path.join(root, 'classes'));
    expect(argumentList).not.toContain('--errorprone-audit-classes');
    expect(runSetting(argumentList, 'errorprone-only')).toBe(ON_ENGINE.join(','));
    expect(written[0]).toBe(
      'nitpicker: Error Prone checks 1 files of main where Lombok rewrites written code (ExtensionMethod)\n',
    );
    const lines = readFileSync(argumentFile, 'utf8').split('\n');
    expect(lines.slice(lines.indexOf('--narrowed'))).toStrictEqual([
      '--narrowed',
      '--sources',
      source,
      '',
    ]);
    expect(parseJson(readFileSync(path.join(plan.reportDir, ENGINE_REPORT), 'utf8'))).toStrictEqual(
      [],
    );
  });

  it('narrows Error Prone to the files and checks the engine cannot answer', () => {
    const { plan, environment, source, generated, argumentFile } = setup();
    const notes: string[] = [];
    const findings = [
      { ...rowIn(source, 'UnicodeDirectionalityCharacters'), line: 1, column: 1 },
      { ...rowIn(generated, 'UnicodeDirectionalityCharacters'), line: 1, column: 1 },
      { ...rowIn(source, 'IdentifierName'), arguments: ['demo.Marked'] },
      { ...mayReportIn(source), rule: '_HandBack', message: 'MisformattedTestData' },
      mayReportIn(source),
      mayReportIn(generated),
    ];

    errorProneOnEngine(plan, environment, {
      run: engineWriting({ findings }),
      log: { write: (text: string) => notes.push(text) },
    });

    const lines = readFileSync(argumentFile, 'utf8').split('\n');
    expect(lines.slice(lines.indexOf('--narrowed'))).toStrictEqual([
      '--narrowed',
      '--sources',
      source,
      '',
    ]);
    expect(lines).not.toContain('--errorprone-flag=-Xep:MisformattedTestData:OFF');
    expect(
      lines.filter((line) => /-Xep:(?:SwitchDefault|Immutable):OFF$/u.test(line)).toSorted(),
    ).toStrictEqual([
      '--errorprone-flag=-Xep:Immutable:OFF',
      '--errorprone-flag=-Xep:SwitchDefault:OFF',
    ]);
    const reported = textsOf(
      listOf(parseJson(readFileSync(path.join(plan.reportDir, ENGINE_REPORT), 'utf8'))).map((row) =>
        JSON.stringify([fieldOf(row, 'message'), fieldOf(row, 'classAnnotations')]),
      ),
    );
    expect(reported).toStrictEqual([JSON.stringify(['[IdentifierName] found', ['demo.Marked']])]);
    expect(notes).toStrictEqual([
      'nitpicker: Error Prone compiles 1 of 2 files of main for 1 checks the engine does not run: MisformattedTestData\n',
    ]);
    expect(argumentFilesToCompile(plan.argumentFiles)).toStrictEqual([argumentFile]);
    expect(planRecordsOf(plan)).toStrictEqual([
      {
        set: 'main',
        plan: 'narrowed',
        reason: 'MisformattedTestData',
        files: 1,
        of: 2,
        checks: ['MisformattedTestData'],
      },
    ]);
  });

  it('reads the sources in the encoding of the compile', () => {
    const { plan, argumentList } = startedWith('-encoding', 'ISO-8859-1');

    expect(flagValue(argumentList, '--encoding')).toBe('ISO-8859-1');
    expect(argumentList.slice(-2)).toStrictEqual([
      ...['--out', `${plan.argumentFiles[0] ?? ''}.engine-report.json`],
    ]);
  });

  it('reads the sources at the language level of a compile that patches the JDK', () => {
    const { plan, environment, argumentFile } = setup(
      '--project-arg=--add-exports=java.base/sun.misc=ALL-UNNAMED',
    );
    const text = readFileSync(argumentFile, 'utf8');
    const started: Started[] = [];

    errorProneOnEngine(plan, environment, { run: engineWriting({ findings: [] }, started) });
    writeFileSync(argumentFile, text.replace('--release=17\n', ''));
    errorProneOnEngine(plan, environment, { run: engineWriting({ findings: [] }, started) });

    const [patched, unset] = started.map(({ argumentList }) => argumentList);
    expect(started).toHaveLength(2);
    expect(patched).not.toContain('--release');
    expect(flagValue(patched, '--source')).toBe('17');
    expect(unset).not.toContain('--release');
    expect(unset).not.toContain('--source');
  });

  it('runs the engine in its Android mode only when the compile sets -XDandroidCompatible=true', () => {
    const started: Started[] = [];
    for (const lines of [
      ['--project-arg=-XDandroidCompatible=true'],
      ['--project-arg=-XDandroidCompatible'],
      [],
    ]) {
      const { plan, environment } = setup(...lines);
      errorProneOnEngine(plan, environment, { run: engineWriting({ findings: [] }, started) });
    }

    expect(
      started.map(({ argumentList }) => argumentList.includes('--android-compatible')),
    ).toStrictEqual([true, false, false]);
  });

  it('gives the module path to the engine apart from the class path', () => {
    const { plan, argumentList } = startedWith('--module-path', '/mods/a.jar');

    const listed = `${plan.argumentFiles[0] ?? ''}.engine-modulepath.txt`;
    expect(argumentList.slice(4, 8)).toStrictEqual([
      ...['--classpath', `${plan.argumentFiles[0] ?? ''}.engine-classpath.txt`],
      ...['--module-path', listed],
    ]);
    expect(readFileSync(listed, 'utf8')).toBe('/mods/a.jar');
    expect(flagValue(argumentList, '--nullaway-packages')).toBe('demo');
  });

  it('runs test sources in the test-only mode of the engine, without NullAway', () => {
    const { argumentList } = startedWith('--test-only');

    expect(argumentList.includes('--test-only')).toBe(true);
    expect(runSetting(argumentList, 'errorprone-only')).toBe(
      ON_ENGINE.filter((check) => check !== NULL_AWAY).join(','),
    );
    expect(argumentList).not.toContain('--nullaway-packages');
  });

  it('tells the engine which checks stay at error level when generated code is quiet', () => {
    const { argumentList } = startedWith('--errorprone-flag=-XepDisableWarningsInGeneratedCode');

    expect(flagValue(argumentList, '--errorprone-quiet-generated')).toBe(
      'UnicodeDirectionalityCharacters',
    );
  });

  it('hands only a file the engine cannot read back to Error Prone, with every check', () => {
    const { plan, environment, source, generated, argumentFile } = setup();
    const notes: string[] = [];
    const findings = [
      rowIn(source, 'SystemOut'),
      rowIn(generated, 'SystemOut'),
      mayReportIn(source),
      mayReportIn(generated),
    ];

    errorProneOnEngine(plan, environment, {
      run: engineWriting({ findings, syntaxErrorFiles: [source] }),
      log: { write: (text: string) => notes.push(text) },
    });

    const lines = readFileSync(argumentFile, 'utf8').split('\n');
    expect(lines.slice(lines.indexOf('--narrowed'))).toStrictEqual([
      '--narrowed',
      '--sources',
      source,
      '',
    ]);
    const record = listOf(planRecordsOf(plan))[0];
    expect(fieldOf(record, 'plan')).toBe('narrowed');
    expect(textsOf(fieldOf(record, 'checks'))).toStrictEqual(
      [...new Set([...ON_ENGINE, ...LEFT])].toSorted(),
    );
    expect(notes[0]).toMatch(/^nitpicker: Error Prone compiles 1 of 2 files of main for /u);
    expect(
      listOf(parseJson(readFileSync(path.join(plan.reportDir, ENGINE_REPORT), 'utf8'))).map((row) =>
        fieldOf(row, 'file'),
      ),
    ).toStrictEqual([]);
  });

  it('leaves every check to Error Prone when the engine fails', () => {
    const run = () => ({ status: 1, stdout: '', stderr: 'no types' });
    const reason = 'no types';
    const { plan, environment, argumentFile } = setup();
    const before = readFileSync(argumentFile, 'utf8');
    const notes: string[] = [];
    const log = { write: (text: string) => notes.push(text) };

    errorProneOnEngine(plan, environment, { run, log });

    expect(notes).toStrictEqual([
      `nitpicker: the engine did not run its Error Prone checks, Error Prone runs them: ${reason}\n`,
    ]);

    expect(readFileSync(argumentFile, 'utf8')).toBe(before);
    expect(readFileSync(path.join(plan.reportDir, ENGINE_REPORT), 'utf8')).toBe('[]');
  });

  it('does nothing without the engine, without the JDK modules or when the project passes options', () => {
    const { plan, environment, argumentFile } = setup(
      '--errorprone-flag=-XepPatchChecks:MissingOverride',
    );
    const before = readFileSync(argumentFile, 'utf8');
    const started: Started[] = [];
    writeFileSync(path.join(plan.reportDir, ENGINE_REPORT), '[{}]');

    errorProneOnEngine(plan, { NITPICKER_ENGINE: 'off' }, { run: engineWriting({}, started) });

    expect(existsSync(path.join(plan.reportDir, ENGINE_REPORT))).toBe(false);
    errorProneOnEngine({ ...plan, javaHome: plan.reportDir }, environment, {
      run: engineWriting({}, started),
    });
    errorProneOnEngine(plan, environment, { run: engineWriting({}, started) });
    expect(started).toStrictEqual([]);
    expect(readFileSync(argumentFile, 'utf8')).toBe(before);
  });

  it('records why the whole source set stays on Error Prone: no engine, no jmods, an option, a failure', () => {
    const { plan, environment } = setup();
    const whole = (reason: string) => [
      { set: 'main', plan: 'whole', reason, files: 2, of: 2, checks: ['*'] },
    ];

    errorProneOnEngine(plan, { NITPICKER_ENGINE: 'off' }, { run: engineWriting({}) });
    expect(planRecordsOf(plan)).toStrictEqual(whole('no engine'));
    errorProneOnEngine({ ...plan, javaHome: plan.reportDir }, environment, {
      run: engineWriting({}),
    });
    expect(planRecordsOf(plan)).toStrictEqual(whole('no jmods or lib/modules'));
    errorProneOnEngine(
      { ...plan, argumentFiles: [path.join(plan.reportDir, 'gone.args')] },
      { NITPICKER_ENGINE: 'off' },
    );
    expect(planRecordsOf(plan)).toStrictEqual([
      { set: 'gone', plan: 'whole', reason: 'no engine', files: 0, of: 0, checks: ['*'] },
    ]);
    errorProneOnEngine(plan, environment, {
      run: () => ({ status: 1, stdout: '', stderr: 'boom\n' }),
    });
    expect(planRecordsOf(plan)).toStrictEqual(whole('boom'));
  });

  it('records the project option, a class file that does not match its source, and a set without sources', () => {
    const optioned = setup('--errorprone-flag=-XepPatchChecks:MissingOverride');
    errorProneOnEngine(optioned.plan, optioned.environment, { run: engineWriting({}) });
    expect(planRecordsOf(optioned.plan)).toStrictEqual([
      {
        set: 'main',
        plan: 'whole',
        reason: 'the project sets the Error Prone option -XepPatchChecks:MissingOverride',
        files: 2,
        of: 2,
        checks: ['*'],
      },
    ]);

    const changed = setup();
    const findings = [
      { file: changed.source, rule: '_Rewritten', line: 2, column: 7, message: 'p.A: field log' },
    ];
    errorProneOnEngine(changed.plan, changed.environment, { run: engineWriting({ findings }) });
    expect(planRecordsOf(changed.plan)).toStrictEqual([
      {
        set: 'main',
        plan: 'whole',
        reason: 'a class file does not match its source (p.A: field log)',
        files: 2,
        of: 2,
        checks: ['*'],
      },
    ]);

    const empty = setup();
    writeFileSync(empty.argumentFile, ['-classpath', '/lib.jar', '--sources', ''].join('\n'));
    errorProneOnEngine(empty.plan, empty.environment, { run: engineWriting({}) });
    expect(planRecordsOf(empty.plan)).toStrictEqual([
      {
        set: 'main',
        plan: 'none',
        reason: 'the engine ran every check that can report there',
        files: 0,
        of: 0,
        checks: [],
      },
    ]);
  });

  it('reads the plan the build writes and finds the JDK of a java command', () => {
    const plan = { reportDir: '/r', argumentFiles: ['/r/main.args'], javaHome: '/jdk' };

    expect(errorPronePlanOf({ ...plan, more: 1 })).toStrictEqual(plan);
    expect(javaHomeOf('java')).toBe('');
    expect(existsSync(path.join(javaHomeOf(process.execPath), 'bin'))).toBe(true);
  });
});

describe('engine diagnostics', () => {
  it('counts a tab to the next multiple of eight, as javac does for the column', () => {
    expect(positionIn('ab\n\t\tx = 1;\n', 2, 17)).toBe(5);
    expect(positionIn('ab\n\t\tx = 1;\n', 1, 2)).toBe(1);
    expect(positionIn('ab\n a\tb', 2, 9)).toBe(6);
  });

  it('gives a row without a line no position, as javac gives a tree it made up', () => {
    const row = { file: '/missing/A.java', rule: 'DeeplyNested', line: 0, column: 0, message: 'm' };

    expect(diagnosticsOf([row])).toStrictEqual([
      {
        file: '/missing/A.java',
        line: -1,
        endLine: -1,
        column: -1,
        position: -1,
        kind: 'WARNING',
        message: 'm',
        classAnnotations: [],
      },
    ]);
  });

  it('adds the engine findings to the Error Prone report unless Error Prone was skipped', () => {
    const { plan } = setup();
    const file = path.join(plan.reportDir, ENGINE_REPORT);

    expect(withEngineDiagnostics([{ line: 1 }], plan.reportDir)).toStrictEqual([{ line: 1 }]);
    writeFileSync(file, '[{"line":2}]');
    expect(withEngineDiagnostics([{ line: 1 }], plan.reportDir)).toStrictEqual([
      { line: 1 },
      { line: 2 },
    ]);
    expect(withEngineDiagnostics({ broken: true }, plan.reportDir)).toStrictEqual({ broken: true });
    writeFileSync(path.join(plan.reportDir, 'errorprone-skipped.txt'), 'no JDK\n');
    expect(withEngineDiagnostics([{ line: 1 }], plan.reportDir)).toStrictEqual([{ line: 1 }]);
  });
});
