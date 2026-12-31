import type { ExceptionEntry } from '../../../../shared/exceptions/finding-exceptions.mts';
import { mkdirSync, mkdtempSync, realpathSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { byCodeUnits } from '../../../../core/scope/mutation-scope.mts';
import { compareFindings } from '../../../../core/diff/comparison/compare.mts';
import { parseAnalyzerReport } from '../../../../core/diff/comparison/finding-schema.mts';
import { fieldOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { withoutRouteFields } from '../../../../core/exceptions/test-support/route-check.mts';
import type { TrackedFinding } from '../../../../core/diff/comparison/model/finding-types.mts';
import { findingsOf, trackedFindingsOf, type JavaFinding } from '../typed/java-values.mts';
import { defined } from '../../builds/test-support/defined.mts';
import { namedInModule, prefixedFinding, readModuleReport } from './module-report.mts';
import { registerTemporaryRoots } from '../../../../core/test-support/temporary-roots.mts';

const ROUTE =
  'If this is intended, add {"rule":"function-lines-limit","paths":["src/main/java/demo/Big.java"],"function":"Big.big","reason":"..."} to "exceptions" in nitpicker.config.json.';
const MOVED_ROUTE =
  'If this is intended, add {"rule":"function-lines-limit","paths":["core/src/main/java/demo/Big.java"],"function":"Big.big","reason":"..."} to "exceptions" in nitpicker.config.json.';
const REPORT_DIRECTORY = 'target/nitpicker';
const temporaryRoots = registerTemporaryRoots();

function write(file: string, text: string): void {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
}

function sarif(results: readonly unknown[] = []): string {
  return JSON.stringify({ runs: [{ tool: { driver: { name: 'PMD', rules: [] } }, results }] });
}

function writeModule(
  moduleDir: string,
  { className, lines, methods = 0 }: { className: string; lines: number; methods?: number },
): void {
  const source = path.join(moduleDir, `src/main/java/demo/${className}.java`);
  write(source, `${Array.from({ length: lines }, () => '').join('\n')}\n`);
  const reports = path.join(moduleDir, REPORT_DIRECTORY);
  write(
    path.join(reports, 'manifest.json'),
    JSON.stringify({ build: 'maven', sourceRoots: ['src/main/java'], testSourceRoots: [] }),
  );
  write(
    path.join(reports, 'pmd.sarif'),
    sarif([
      {
        ruleId: 'EmptyCatchBlock',
        message: { text: 'Avoid empty catch blocks' },
        locations: [
          {
            physicalLocation: {
              artifactLocation: { uri: `file://${source}` },
              region: { startLine: 2 },
            },
          },
        ],
      },
    ]),
  );
  write(path.join(reports, 'spotbugs.sarif'), sarif());
  write(path.join(reports, 'errorprone.json'), '[]');
  write(path.join(reports, 'format.txt'), '');
  write(path.join(reports, 'jacoco.xml'), '<report name="demo"></report>');
  write(path.join(reports, 'checkstyle.xml'), '<checkstyle version="10.21.1"></checkstyle>');
  write(path.join(reports, 'structure.json'), '[]');
  const file = `src/main/java/demo/${className}.java`;
  write(
    path.join(reports, 'classes.json'),
    JSON.stringify({
      files: { [file]: { package: 'demo', imports: [] } },
      classes: [{ file, name: className, kind: 'class', start: 1, methods, fields: 0 }],
    }),
  );
  write(path.join(reports, 'jdeps.txt'), '');
  write(path.join(reports, 'jdeps-classes.txt'), `demo.${className}\n`);
  write(path.join(reports, 'duplicates.json'), JSON.stringify({ runs: [] }));
}

function writeProjectDuplicates(root: string): void {
  write(path.join(root, REPORT_DIRECTORY, 'duplicates.json'), JSON.stringify({ runs: [] }));
}

function mavenProject(): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-java-modules-')));
  temporaryRoots.push(root);
  writeModule(path.join(root, 'core'), { className: 'Adder', lines: 320 });
  writeModule(path.join(root, 'app'), { className: 'Main', lines: 10, methods: 21 });
  writeProjectDuplicates(root);
  return root;
}

const summary = (findings: readonly JavaFinding[]): string[][] =>
  findings
    .filter(({ tool }) => tool !== 'coupling')
    .map(({ tool, rule, path: file }) => [tool, rule, file])
    .sort((left, right) => byCodeUnits(left.join(','), right.join(',')));

describe('readModuleReport findings', () => {
  it('reads each Maven module report and prefixes its paths with the module folder', () => {
    const root = mavenProject();
    const findings = readModuleReport(root, [path.join(root, 'app'), path.join(root, 'core')], {
      reportDirectory: REPORT_DIRECTORY,
    }).findings;
    expect(summary(findings)).toEqual([
      ['pmd', 'EmptyCatchBlock', 'app/src/main/java/demo/Main.java'],
      ['pmd', 'EmptyCatchBlock', 'core/src/main/java/demo/Adder.java'],
      ['structure', 'class-methods-limit', 'app/src/main/java/demo/Main.java'],
      ['structure', 'file-lines-limit', 'core/src/main/java/demo/Adder.java'],
    ]);
    const coupling = findings
      .filter(({ tool }) => tool === 'coupling')
      .map(({ rule, path: file, identity }) => `${rule} ${file} ${identity ?? ''}`);
    expect(coupling).toHaveLength(21);
    expect(new Set(coupling).size).toBe(coupling.length);
  });

  it('hashes structure methods in a sibling source root within the reactor', () => {
    const root = mavenProject();
    const module = path.join(root, 'app');
    const file = '../shared/src/shared/Raw.java';
    write(path.join(module, file), 'class Raw {\n  int value() { return 1; }\n}\n');
    write(
      path.join(module, REPORT_DIRECTORY, 'structure.json'),
      JSON.stringify([
        {
          file,
          name: 'Raw.value',
          start: 2,
          end: 2,
          lines: 51,
          complexity: 10,
          signature: 'Raw.value()',
        },
      ]),
    );
    const findings = readModuleReport(root, [module], {
      reportDirectory: REPORT_DIRECTORY,
    }).findings;
    expect(
      findings
        .filter(({ rule }) => rule === 'function-lines-limit')
        .map(({ path: file, identity }) => [file, identity]),
    ).toEqual([
      [
        'shared/src/shared/Raw.java',
        'function:Raw.value:occurrence:1:source:096551d15cee352ad0d88e80',
      ],
    ]);
    const parsed: unknown = parseAnalyzerReport({ findings }, 'java');
    expect(withoutRouteFields(findingsOf(fieldOf(parsed, 'findings')))).toEqual(findings);
  });

  it('rejects structure sources outside the trusted reactor root', () => {
    const root = mavenProject();
    const module = path.join(root, 'app');
    write(
      path.join(module, REPORT_DIRECTORY, 'structure.json'),
      JSON.stringify([
        {
          file: '../../outside/Raw.java',
          name: 'Raw.value',
          start: 1,
          end: 1,
          complexity: 1,
          signature: 'Raw.value()',
        },
      ]),
    );
    expect(
      () => readModuleReport(root, [module], { reportDirectory: REPORT_DIRECTORY }).findings,
    ).toThrow('Source path escapes the project');
  });

  it('reads a single module at the project root without a prefix', () => {
    const root = mavenProject();
    const findings = readModuleReport(root, [path.join(root, 'app')], {
      reportDirectory: REPORT_DIRECTORY,
    }).findings;
    expect(summary(findings)).toEqual([
      ['pmd', 'EmptyCatchBlock', 'app/src/main/java/demo/Main.java'],
      ['structure', 'class-methods-limit', 'app/src/main/java/demo/Main.java'],
    ]);
    const single = path.join(root, 'app');
    expect(
      summary(readModuleReport(single, [single], { reportDirectory: REPORT_DIRECTORY }).findings),
    ).toEqual([
      ['pmd', 'EmptyCatchBlock', 'src/main/java/demo/Main.java'],
      ['structure', 'class-methods-limit', 'src/main/java/demo/Main.java'],
    ]);
  });

  it('gives each module its path so a slow test is compared with the base file of that module', () => {
    const root = mavenProject();
    const base = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-modules-base-'));
    temporaryRoots.push(base);
    const testSource =
      'package demo;\nclass AdderTest {\n  @Test\n  void adds() {\n    check();\n  }\n}\n';
    const testFile = 'src/test/java/demo/AdderTest.java';
    write(path.join(root, 'core', testFile), testSource);
    write(path.join(base, 'core', testFile), testSource);
    const results = path.join(root, 'core', REPORT_DIRECTORY, 'test-results/surefire');
    write(
      path.join(results, 'TEST-demo.AdderTest.xml'),
      '<testsuite name="demo.AdderTest"><testcase classname="demo.AdderTest" name="adds()" time="9"/></testsuite>',
    );
    const manifestFile = path.join(root, 'core', REPORT_DIRECTORY, 'manifest.json');
    write(
      manifestFile,
      JSON.stringify({
        build: 'maven',
        sourceRoots: ['src/main/java'],
        testSourceRoots: ['src/test/java'],
      }),
    );
    const slow = (baselineRoot: string | undefined): string[] =>
      readModuleReport(root, [path.join(root, 'app'), path.join(root, 'core')], {
        reportDirectory: REPORT_DIRECTORY,
        baseline: { snapshot: 'head', baselineRoot },
      })
        .findings.filter(({ tool }) => tool === 'test-runtime')
        .map(({ path: file }) => file);

    expect(slow(base)).toEqual([]);
    expect(slow(undefined)).toEqual([`core/${testFile}`]);
    write(path.join(base, 'core', testFile), testSource.replace('check()', 'other()'));
    expect(slow(base)).toEqual([`core/${testFile}`]);
  });

  it('keeps a class of the same name in two modules apart, each on its own file', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-java-modules-')));
    temporaryRoots.push(root);
    writeModule(path.join(root, 'core'), { className: 'Same', lines: 5 });
    writeModule(path.join(root, 'app'), { className: 'Same', lines: 5 });
    writeProjectDuplicates(root);
    write(path.join(root, 'app', REPORT_DIRECTORY, 'jdeps-classes.txt'), 'demo.Same\ndemo.Main\n');
    write(path.join(root, 'app', REPORT_DIRECTORY, 'jdeps.txt'), '   demo.Main -> demo.Same app\n');

    const coupling = readModuleReport(root, [path.join(root, 'app'), path.join(root, 'core')], {
      reportDirectory: REPORT_DIRECTORY,
    })
      .findings.filter(
        ({ identity, path: file }) => identity === 'module:fanIn' && file.endsWith('Same.java'),
      )
      .map((finding) => `${finding.path} ${textOf(fieldOf(fieldOf(finding, 'metric'), 'value'))}`);

    expect(coupling.toSorted()).toEqual([
      'app/src/main/java/demo/Same.java 1',
      'core/src/main/java/demo/Same.java 0',
    ]);
  });

  it('gives a module the same coupling identities whether it is the only one or not', () => {
    const root = mavenProject();
    const coupling = (modules: readonly string[]): string[] =>
      readModuleReport(
        root,
        modules.map((name) => path.join(root, name)),
        { reportDirectory: REPORT_DIRECTORY },
      )
        .findings.filter(
          ({ tool, path: file, identity }) =>
            tool === 'coupling' && !file.startsWith('app/') && !(identity ?? '').includes('app/'),
        )
        .map(({ path: file, identity }) => `${file} ${identity ?? ''}`)
        .toSorted();

    const alone = coupling(['core']);
    expect(alone.filter((identity) => identity.endsWith('demo:modules'))).toEqual([
      '. package:core/demo:modules',
    ]);
    expect(coupling(['app', 'core'])).toEqual(alone);
  });

  it('scopes a Maven module whose CPD run failed to that module across the reactor', () => {
    const base = reactor({ legacy: 'failed', modular: 'none' });
    const head = reactor({ legacy: 'clone', modular: 'clone', fresh: 'failed' });

    const result = compareFindings({
      baseFindings: base,
      headFindings: head,
      touchedCode: undefined,
      unknownOnBase: undefined,
    });

    expect(
      findingsOf(fieldOf(result, 'newFindings'))
        .filter(({ tool }) => tool === 'duplicates')
        .map(({ rule, path: file, classification }) => `${rule} ${file} ${classification ?? ''}`),
    ).toEqual([
      'cpd-not-run fresh tool-error',
      'duplicate-clone legacy/src/main/java/demo/A.java descriptive',
      'duplicate-clone modular/src/main/java/demo/A.java enforceable',
    ]);
    expect(defined(base.find(({ rule }) => rule === 'cpd-not-run'))['notRunScope']).toEqual([
      'legacy/src/main/java',
    ]);
  });

  it('drops guard findings on files outside the project, so the report still parses', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-java-reactor-')));
    const outside = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-java-elsewhere-')));
    temporaryRoots.push(root, outside);
    writeProjectDuplicates(root);
    const files = ['X', 'Y'].map((name) => path.join(outside, `src/p/${name}.java`));
    for (const file of files) {
      write(
        file,
        `class ${path.basename(file, '.java')} {\n  int run(int rate) {\n${LOGIC}\n  }\n}\n`,
      );
    }
    const platform = path.join(root, 'platform');
    cpdModule(platform, 'none');
    write(path.join(platform, REPORT_DIRECTORY, 'cpd.xml'), cpdReport(files));
    write(
      path.join(platform, REPORT_DIRECTORY, 'javac-lint.txt'),
      `${path.relative(platform, files[0] ?? '')}:3: warning: [rawtypes] found raw type: List\n`,
    );

    const findings = readModuleReport(root, [platform], {
      reportDirectory: REPORT_DIRECTORY,
    }).findings;

    expect(findings.filter(({ tool }) => ['duplicates', 'javac'].includes(tool))).toEqual([]);
    const parsed: unknown = parseAnalyzerReport({ findings }, 'java');
    expect(withoutRouteFields(findingsOf(fieldOf(parsed, 'findings')))).toEqual(findings);
  });

  it('places the source roots of a failed Maven module under its folder before it scopes them', () => {
    const findings = reactor({ outside: 'failed', platform: 'failed' }, (module) =>
      module === 'outside' ? ['src/main/java', '../shared/src'] : ['../../elsewhere/src'],
    );

    expect(
      findings
        .filter(({ rule }) => rule === 'cpd-not-run')
        .map(({ path: file, toolNotRun, notRunScope }) => [file, toolNotRun, notRunScope]),
    ).toEqual([
      ['outside', true, ['outside/src/main/java', 'shared/src']],
      ['platform', undefined, undefined],
    ]);
  });

  it('names the module folder in the exception a module class limit offers and honours', () => {
    const root = mavenProject();
    const modules = [path.join(root, 'app'), path.join(root, 'core')];
    const classLimits = (exceptions: readonly ExceptionEntry[]): JavaFinding[] =>
      readModuleReport(root, modules, {
        reportDirectory: REPORT_DIRECTORY,
        exceptions,
      }).findings.filter(({ rule }) => rule === 'class-methods-limit');
    const main = 'app/src/main/java/demo/Main.java';

    const offered = classLimits([]).map(({ message }) =>
      parseJson(/\{"rule".*?\}/u.exec(message ?? '')?.[0] ?? '{}'),
    );

    expect(offered).toEqual([{ rule: 'class-methods-limit', paths: [main], reason: '...' }]);
    expect(classLimits([{ rule: 'class-methods-limit', paths: ['app/src/**'] }])).toEqual([]);
    expect(classLimits([{ rule: 'class-methods-limit', paths: ['src/**'] }])).toHaveLength(1);
  });
});

describe('prefixedFinding', () => {
  it('moves the path of a module finding and the file its exception sentence names', () => {
    const finding = {
      tool: 'structure',
      rule: 'function-lines-limit',
      path: 'src/main/java/demo/Big.java',
      identity: 'function:Big.big:occurrence:1:source:abc',
      message: `Big.big has 51 lines; limit is 50. ${ROUTE}`,
      classification: 'enforceable',
      ratchet: {
        key: 'function:Big.big:occurrence:1:lines',
        value: 51,
        heldMessage: 'Big.big: 51 lines (limit 50), allowed because base was {base}.',
        worseMessage: `Big.big grew from {base} to 51 lines (limit 50). ${ROUTE}`,
      },
    };

    expect(prefixedFinding(finding, 'core')).toEqual({
      ...finding,
      path: 'core/src/main/java/demo/Big.java',
      message: `Big.big has 51 lines; limit is 50. ${MOVED_ROUTE}`,
      ratchet: {
        ...finding.ratchet,
        worseMessage: `Big.big grew from {base} to 51 lines (limit 50). ${MOVED_ROUTE}`,
      },
    });
  });

  it('leaves a root module finding as it is', () => {
    const finding = {
      tool: 'pmd',
      rule: 'UnusedPrivateField',
      path: 'src/main/java/demo/A.java',
      identity: 'fp:nitpicker/subject=Avoid unused field: added',
      message: 'Avoid unused field: added',
      classification: 'enforceable',
    };

    expect(prefixedFinding(finding, '')).toEqual(finding);
  });
});

const LOGIC = Array.from(
  { length: 12 },
  (_, index) => `    total += compute(${String(index)}) * rate;`,
).join('\n');

function cpdReport(files: readonly string[]): string {
  const sides = files
    .map((file) => `<file path="${file}" line="2" endline="9" begintoken="0" endtoken="9"/>`)
    .join('');
  const duplication =
    files.length === 0 ? '' : `<duplication lines="8" tokens="120">${sides}</duplication>`;
  return `<?xml version="1.0"?>\n<pmd-cpd>${duplication}</pmd-cpd>\n`;
}

function cpdModule(moduleDir: string, outcome: string): void {
  writeModule(moduleDir, { className: 'Main', lines: 5 });
  const reports = path.join(moduleDir, REPORT_DIRECTORY);
  if (outcome === 'failed') {
    write(path.join(reports, 'cpd-failed.txt'), '1\n');
    return;
  }
  const names = outcome === 'clone' ? ['A', 'B'] : [];
  const files = names.map((name) => path.join(moduleDir, `src/main/java/demo/${name}.java`));
  for (const name of names) {
    write(
      path.join(moduleDir, `src/main/java/demo/${name}.java`),
      `class ${name} {\n  int run(int rate) {\n    int total = 0;\n${LOGIC}\n    return total;\n  }\n}\n`,
    );
  }
  write(path.join(reports, 'cpd.xml'), cpdReport(files));
}

function reactor(
  modules: Readonly<Record<string, string>>,
  sourceRootsOf?: (module: string) => string[],
): TrackedFinding[] {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-java-reactor-')));
  temporaryRoots.push(root);
  writeProjectDuplicates(root);
  for (const [module, outcome] of Object.entries(modules)) {
    cpdModule(path.join(root, module), outcome);
    if (sourceRootsOf !== undefined) {
      write(
        path.join(root, module, REPORT_DIRECTORY, 'manifest.json'),
        JSON.stringify({ build: 'maven', sourceRoots: sourceRootsOf(module), testSourceRoots: [] }),
      );
    }
  }
  const moduleDirs = Object.keys(modules).map((module) => path.join(root, module));
  return trackedFindingsOf(
    readModuleReport(root, moduleDirs, { reportDirectory: REPORT_DIRECTORY }).findings,
  );
}

describe('readModuleReport', () => {
  it('waits for the duplicates that another process looks for', () => {
    const root = mavenProject();
    const awaitDuplicates = vi.fn();

    readModuleReport(root, [path.join(root, 'app'), path.join(root, 'core')], {
      reportDirectory: REPORT_DIRECTORY,
      awaitDuplicates,
    });

    expect(awaitDuplicates).toHaveBeenCalledOnce();
  });

  it('returns the imports between the Maven modules with module-prefixed paths', () => {
    const root = mavenProject();
    write(
      path.join(root, 'core/src/main/java/demo/Adder.java'),
      'package demo;\n\npublic class Adder {\n  public static int add() { return 1; }\n}\n',
    );
    write(
      path.join(root, 'app/src/main/java/demo/Main.java'),
      'package demo.app;\n\nimport demo.Adder;\n\npublic class Main {\n  int run() { return Adder.add(); }\n}\n',
    );

    const report = readModuleReport(root, [path.join(root, 'app'), path.join(root, 'core')], {
      reportDirectory: REPORT_DIRECTORY,
    });

    expect(report.imports).toEqual([
      {
        from: 'app/src/main/java/demo/Main.java',
        to: 'core/src/main/java/demo/Adder.java',
        names: [{ name: 'Adder' }, { name: 'Adder.add' }],
      },
    ]);
  });
});

it.each([
  [undefined, '.', 'app', 'status:Killed'],
  [':app', '.', '.', 'status:Killed@:app'],
  [':', '.', '.', 'status:Killed'],
  [':app', 'A.java', 'app/A.java', 'status:Killed'],
])(
  'names a finding of the Gradle project %s at %s as the Gradle tasks do',
  (project, at, expected, identity) => {
    const finding = {
      tool: 'pit',
      rule: 'mutation-summary',
      path: at,
      identity: 'status:Killed',
      message: 'Killed mutants',
      classification: 'descriptive',
    };

    const named = namedInModule(finding, 'app', project);

    expect([named.path, named.identity]).toEqual([expected, identity]);
  },
);
