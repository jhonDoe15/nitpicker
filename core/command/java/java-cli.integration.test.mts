import { readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { tmpdir } from 'node:os';
import { pathToFileURL } from 'node:url';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import {
  exactText,
  maskedDiagnostics,
} from '../../diff/reporting/test-support/output-expectations.mts';
import { commit, fixtureGit } from '../../diff/git/test-support/git-repository.mts';
import {
  JAVA_CONFIG,
  unusedFieldConsoleEntry,
  unusedFieldFields,
  unusedFieldMessage,
  useGradleFixtures,
  useMavenFixtures,
} from './test-support/java-cli-harness.mts';
import {
  type RunNotes,
  consoleRunNotes,
  withHeadRunNotes,
  junitRunNotes,
  sarifRunNotes,
} from './test-support/run-notes.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { labelsOf, pickFields, toolNames, whereField } from '../test-support/report-readers.mts';
import { linkSentence } from '../../../shared/messages/test-support/link-sentence.mts';
import { docsUrl } from '../../../shared/messages/docs-url.mts';
import { fieldOf, listOf, parseJson } from '../../../shared/values/readers.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['java', 'python', 'go']);

const ENGINE = process.env['NITPICKER_ENGINE'];
const EMPTY_JDEPS = { 'jdeps/jdeps.txt': '', 'jdeps/jdeps-classes.txt': '' };
const addedField = unusedFieldMessage('added');
const xmlText = (text: string) =>
  text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&apos;');

const CLONE_MESSAGE = [
  'This code repeats src/main/java/demo/Second.java:3 (30 lines).',
  'Keep one copy and call it from both places.',
  'If the repetition is intended, add src/main/java/demo/First.java or',
  'src/main/java/demo/Second.java to "exclude" in nitpicker.config.json.',
].join(' ');

const CLONE_PAIR = 'pair:src/main/java/demo/First.java|src/main/java/demo/Second.java';
// The engine runs in the fake Maven build, and there PMD CPD reports the clone in place of jscpd.
const CLONE_REPORTS = {
  'a Gradle build': [`${CLONE_PAIR}:fragment:41aa749b80d76291fc31cc1b:occurrence:1`, 381],
  'a Maven build': [`cpd:${CLONE_PAIR}:fragment:9f0a5cfa69c8eb219c987d00:occurrence:1`, 347],
} as const;

// The fake Maven build runs the effects step, and with the engine off it reports the rules as not run;
// the fake Gradle build writes its reports directly and has no effects step.
const EFFECTS_NOT_RUN =
  '  effects/effects-unavailable . The effects rules did not run: they run on the nitpicker engine, and it is off (NITPICKER_ENGINE=off)';

const UNUSED_FIELD_HELP_URI = docsUrl('docs/rules/java-pmd.md', 'pmd-unusedprivatefield');

const addedFieldOutput = (runNotes: RunNotes): unknown =>
  expect.stringMatching(exactText`Base: comparison-base (argument)

Quality gate summary
✖ 1 new enforceable violation
${unusedFieldConsoleEntry('added', 4)}
${consoleRunNotes(runNotes)}Full diagnostics: ${tmpdir()}/nitpicker-java-out-${/[A-Za-z0-9]{6}/}/reports/report.txt
`);

describe.each([
  ['a Gradle build', useGradleFixtures, 'none'],
  ['a Maven build', useMavenFixtures, 'error-prone'],
] as const)('nitpicker with "preset": "java" on %s', (name, useFixtures, runNotes) => {
  const { build, run, runCli, temporaryRoot, ...fixtures } = useFixtures(nitpickerCli);
  const repository = (files: Readonly<Record<string, string>> = {}) =>
    fixtures.repository({ ...EMPTY_JDEPS, ...files });
  beforeAll(async () => {
    fixtures.stubEnvironment();
    await run(repository());
    vi.unstubAllEnvs();
  });
  it('passes when the change adds no finding and keeps the legacy one baselined', async () => {
    const root = repository();
    writeFiles(root, {
      'src/main/java/demo/A.java': 'package demo;\n\n\n\npublic final class A {}\n',
    });
    commit(root, 'move only');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(toolNames(result.json('summary.json'))).toEqual(['java', 'repository-hygiene']);
  });
  it('fails on a new enforceable finding and reports it in text, JSON, SARIF and JUnit', async () => {
    const root = repository();
    writeFiles(root, {
      'violations.txt': 'Avoid unused field: legacy\nAvoid unused field: added\n',
    });
    commit(root, 'add violation');

    const result = await run(root);

    expect({ exitCode: result.exitCode, output: result.text }).toEqual({
      exitCode: 1,
      output: addedFieldOutput(runNotes),
    });
    expect(result.output.out).toEqual(addedFieldOutput(runNotes));
    expect(
      pickFields(
        parseJson(readFileSync(path.join(result.reports, 'new-findings.json'), 'utf8')),
        'helpUri',
      ),
    ).toEqual([[UNUSED_FIELD_HELP_URI]]);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'pmd',
        rule: 'UnusedPrivateField',
        path: 'src/main/java/demo/A.java',
        identity: 'fp:nitpicker/subject=Avoid unused field: added',
        message: addedField,
        ...unusedFieldFields(),
        classification: 'enforceable',
        location: { line: 4 },
      },
    ]);
    expect(readFileSync(path.join(result.reports, 'report.sarif'), 'utf8')).toEqual(
      expect.stringMatching(exactText`{
  "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
  "version": "2.1.0",
  "runs": [
    {
      "tool": {
        "driver": {
          "name": "nitpicker",
          "informationUri": "https://github.com/jhonDoe15/nitpicker",
          "rules": [
            {
              "id": "pmd/UnusedPrivateField",
              "name": "UnusedPrivateField",
              "shortDescription": {
                "text": "Detects when a private field is declared and/or assigned a value, but not used."
              },
              "helpUri": ${JSON.stringify(UNUSED_FIELD_HELP_URI)},
              "properties": {
                "tags": [
                  "simplification"
                ]
              }
            }
          ]
        }
      },
      "originalUriBaseIds": {
        "%SRCROOT%": {
          "uri": ${JSON.stringify(`${pathToFileURL(realpathSync(root)).href}/`)},
          "description": {
            "text": "The root of the git repository the findings are in."
          }
        }
      },
      "columnKind": "utf16CodeUnits",
      "invocations": [
        {
          "executionSuccessful": true,
          "toolExecutionNotifications": ${sarifRunNotes(runNotes)}
        }
      ],
      "results": [
        {
          "ruleId": "pmd/UnusedPrivateField",
          "level": "error",
          "baselineState": "new",
          "message": {
            "text": ${JSON.stringify(addedField)}
          },
          "locations": [
            {
              "physicalLocation": {
                "artifactLocation": {
                  "uri": "src/main/java/demo/A.java",
                  "uriBaseId": "%SRCROOT%"
                },
                "region": {
                  "startLine": 4
                }
              }
            }
          ],
          "partialFingerprints": {
            "nitpickerIdentity/v1": "${/[a-f0-9]{64}/}"
          }
        }
      ]
    }
  ]
}
`),
    );
    expect(readFileSync(path.join(result.reports, 'report.junit.xml'), 'utf8')).toEqual(
      expect.stringMatching(exactText`<?xml version="1.0" encoding="UTF-8"?>
<testsuite name="quality.diff" tests="3" failures="1" errors="0" time="${/[0-9]+(?:\.[0-9]+)?/}">
  <testcase classname="quality.diff" name="java" time="${/[0-9]+(?:\.[0-9]+)?/}"></testcase>
  <testcase classname="quality.diff" name="repository-hygiene" time="${/[0-9]+(?:\.[0-9]+)?/}"></testcase>
  <testcase classname="quality.diff.new-findings" name="pmd/UnusedPrivateField src/main/java/demo/A.java:4" time="${/[0-9]+(?:\.[0-9]+)?/}"><failure message="${xmlText(addedField)}" type="pmd/UnusedPrivateField">${xmlText(addedField)}</failure></testcase>
${junitRunNotes(runNotes)}</testsuite>
`),
    );
  });
  it('honours exclude from nitpicker.config.json', async () => {
    const root = repository();
    writeFiles(root, {
      'nitpicker.config.json': '{ "preset": "java", "exclude": ["src/main/java/demo/**"] }\n',
      'violations.txt': 'Avoid unused field: legacy\nAvoid unused field: added\n',
    });
    commit(root, 'add violation in an excluded path');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(result.json('new-findings.json')).toEqual([]);
  });
  it('fails a newly added clone', async () => {
    vi.stubEnv('NITPICKER_ENGINE', ENGINE);
    const body = Array.from(
      { length: 12 },
      (_, i) =>
        `    int v${String(i)} = compute(a, b) + ${String(i)} * helper(a);\n    if (v${String(i)} > 10) { total += v${String(i)}; }`,
    ).join('\n');
    const source = (name: string) =>
      `package demo;\n\npublic final class ${name} {\n  int run(int a, int b) {\n    int total = 0;\n${body}\n    return total;\n  }\n}\n`;
    const root = repository({ 'src/main/java/demo/First.java': source('First') });
    writeFiles(root, { 'src/main/java/demo/Second.java': source('Second') });
    commit(root, 'copy the class');

    const result = await run(root);

    const onlyClone: unknown = expect.stringMatching(exactText`Base: comparison-base (argument)

Quality gate summary
✖ 1 new enforceable violation
  src/main/java/demo/First.java
    line 3: ${CLONE_MESSAGE} [duplicates/duplicate-clone]
Full diagnostics: ${tmpdir()}/nitpicker-java-out-${/[A-Za-z0-9]{6}/}/reports/report.txt
`);
    const amongEngineFindings: unknown = expect.stringContaining(
      '    line 3: This code repeats src/main/java/demo/Second.java:3 (30 lines).',
    );
    expect({ exitCode: result.exitCode, output: result.text }).toEqual({
      exitCode: 1,
      output: name === 'a Maven build' ? amongEngineFindings : onlyClone,
    });
    const [identity, value] = CLONE_REPORTS[name];
    const found = whereField(result.json('new-findings.json'), 'rule', 'duplicate-clone');
    const clones = whereField(found, 'path', 'src/main/java/demo/First.java');
    expect(clones).toEqual([
      {
        tool: 'duplicates',
        rule: 'duplicate-clone',
        path: 'src/main/java/demo/First.java',
        identity,
        message: CLONE_MESSAGE,
        classification: 'enforceable',
        location: { line: 3 },
        ratchet: {
          key: `${CLONE_PAIR}:clone`,
          value,
          divisible: true,
          mustKeepUnchangedLines: [
            { path: 'src/main/java/demo/First.java', startLine: 3, endLine: 32 },
            { path: 'src/main/java/demo/Second.java', startLine: 3, endLine: 32 },
          ],
        },
      },
    ]);
  });
  it('reports a build failure on head as a tool error with exit 2 instead of throwing', async () => {
    const root = repository();
    writeFiles(root, build.failure.files);
    fixtureGit(root, ['rm', '-q', 'violations.txt']);
    commit(root, 'break the build');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(result.output.err).toBe('');
    expect(fieldOf(result.json('summary.json'), 'overallStatus')).toBe('tool-error');
    expect(result.json('tool-errors.json')).toEqual([
      {
        tool: 'java',
        snapshot: 'head',
        rule: build.failure.error.rule,
        path: '.',
        message: build.failure.error.message('head', result.reports),
      },
    ]);
  });
  it('reports a build failure on base as a tool error with exit 2', async () => {
    const root = repository(build.failure.files);
    fixtureGit(root, ['rm', '-q', ...Object.keys(build.failure.files)]);
    commit(root, 'fix the build');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(fieldOf(result.json('summary.json'), 'overallStatus')).toBe('tool-error');
    expect(result.json('tool-errors.json')).toEqual([
      {
        tool: 'java',
        snapshot: 'base',
        rule: build.failure.error.rule,
        path: '.',
        message: build.failure.error.message('base', result.reports),
      },
    ]);
  });
  describe('on a base whose tests fail', () => {
    const failing = (name: string) =>
      `<testsuite name="demo.ATest"><testcase classname="demo.ATest" name="${name}">` +
      '<failure message="expected: 1"/></testcase></testsuite>';
    const repaired = (
      root: string,
      {
        write = {},
        remove = [],
      }: {
        readonly write?: Readonly<Record<string, string>>;
        readonly remove?: readonly string[];
      },
    ) => {
      if (remove.length > 0) {
        fixtureGit(root, ['rm', '-q', ...remove]);
      }
      writeFiles(root, write);
      commit(root, 'repair the tests');
    };

    it('records the failing base as a note and passes a change that repairs it', async () => {
      const root = repository(build.redBase.files(failing('works')));
      repaired(root, build.redBase.repair);

      const result = await run(root);

      expect(result.exitCode, result.text).toBe(0);
      expect(result.json('tool-errors.json')).toEqual([]);
      expect(result.json('notes.json')).toEqual(
        withHeadRunNotes(runNotes, 1, [
          {
            tool: 'java',
            snapshot: 'base',
            rule: 'tests-failed',
            path: '.',
            message: `Tests fail on the base:\n  demo.ATest.works: expected: 1\n${linkSentence('baseTestsFail')}`,
          },
        ]),
      );
      expect(result.output.out.split('\n').filter((line) => line.startsWith('Note:'))).toEqual([
        "Note: the project's tests fail on the base (java).",
      ]);
    });

    it.runIf('modules' in build.redBase)(
      'names the failing module of a multi-module build',
      async () => {
        const modules = 'modules' in build.redBase ? build.redBase.modules : undefined;
        const root = repository(modules?.files(failing('works')));
        repaired(root, modules?.repair ?? {});

        const result = await run(root);

        expect(result.exitCode, result.text).toBe(0);
        expect(labelsOf(result.json('notes.json'), 'message')).toEqual([
          `Tests fail on the base in core:\n  demo.ATest.works: expected: 1\n${linkSentence('baseTestsFail')}`,
        ]);
      },
    );

    it('reads the base as red and fails the head whose tests fail too, with exit 1', async () => {
      const root = repository(build.redBase.files(failing('works')));
      writeFiles(root, {
        'src/main/java/demo/B.java': 'package demo;\n\npublic final class B {}\n',
      });
      commit(root, 'change something else');

      const result = await run(root);

      expect({
        exitCode: result.exitCode,
        errors: labelsOf(result.json('tool-errors.json'), 'snapshot', 'rule'),
        notes: result.json('notes.json'),
      }).toEqual({
        exitCode: 1,
        errors: ['head tests-failed'],
        notes: withHeadRunNotes(runNotes, 2, [
          {
            tool: 'java',
            snapshot: 'base',
            rule: 'tests-failed',
            path: '.',
            message: `Tests fail on the base:\n  demo.ATest.works: expected: 1\n${linkSentence('baseTestsFail')}`,
          },
        ]),
      });
    });

    it('leads the summary with tests that fail only on the head, and exits 1', async () => {
      const root = repository();
      writeFiles(root, build.redBase.files(failing('works')));
      commit(root, 'break a test');
      const result = await run(root);

      expect(result.exitCode, result.text).toBe(1);
      expect(result.output.out.split('\n').filter((line) => line.startsWith('✖'))).toEqual([
        '✖ 1 test fails; coverage, CRAP and mutation were skipped, the other checks ran. ' +
          'Fix the tests and rerun:',
      ]);
      expect(labelsOf(result.json('tool-errors.json'), 'tool', 'snapshot', 'rule')).toEqual([
        'tests head tests-failed',
      ]);
    });
  });
  it('lets an exception entry for the rule and path allow a new finding', async () => {
    const root = repository();
    const config = `${JSON.stringify({
      ...JAVA_CONFIG,
      exceptions: [
        {
          rule: 'pmd/UnusedPrivateField',
          paths: ['src/main/java/demo/A.java'],
          reason: 'generated holder',
        },
      ],
    })}\n`;
    writeFiles(root, {
      'nitpicker.config.json': config,
      'violations.txt': 'Avoid unused field: legacy\nAvoid unused field: added\n',
    });
    commit(root, 'add a violation with an exception');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(result.json('new-findings.json')).toEqual([]);
  });
  it('reports a missing build tool binary as a tool error', async () => {
    const binary = path.join(temporaryRoot('nitpicker-java-none-'), 'no-build-tool');
    build.missingBinary.stub(binary);
    const root = repository();
    writeFiles(root, { 'notes.txt': 'edited\n' });

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(listOf(result.json('tool-errors.json'))[0]).toEqual({
      tool: 'java',
      snapshot: 'base',
      rule: build.missingBinary.rule,
      path: '.',
      message: build.missingBinary.message(binary, result.reports),
    });
  });
  it('gates a snapshot with --all', async () => {
    const effectsNotes = name === 'a Maven build' ? [EFFECTS_NOT_RUN] : [];
    const root = repository();
    const reports = path.join(temporaryRoot('nitpicker-java-snapshot-'), 'reports');
    const out = { text: '' };

    const exitCode = await runCli({
      arguments_: ['--all', '--output', reports],
      environment: { NO_COLOR: '1' },
      currentProjectRoot: root,
      stdout: { write: (value: string) => (out.text += value) },
      stderr: { write: () => undefined },
    });

    expect(exitCode).toBe(1);
    expect(maskedDiagnostics(out.text)).toEqual(
      [
        '',
        'Quality snapshot summary',
        '✖ 1 enforceable finding',
        unusedFieldConsoleEntry('legacy', 3),
        ...(effectsNotes.length === 0
          ? []
          : ['Design note for review (not failing): 1 in the snapshot', ...effectsNotes]),
        `${consoleRunNotes(runNotes, false)}By analyzer:`,
        `  java: 1 enforceable, ${String(effectsNotes.length)} descriptive`,
        '  1 analyzer ran clean',
        'Full diagnostics: <path>',
        '',
      ].join('\n'),
    );
  });
});
