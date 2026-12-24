import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { parseAnalyzerReport } from '../../../../../core/diff/comparison/finding-schema.mts';
import { withoutRouteFields } from '../../../../../core/exceptions/test-support/route-check.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { exceptionHint } from '../../../../../shared/rules/exceptions.mts';
import { kotlinFormatAdvice } from '../../kotlin/style/kotlin-format-advice.mts';
import {
  javaFindingsOf,
  rootReports,
  KOTLIN_SOURCE,
  kotlinFindings,
  projectWithKotlinReports,
  removeTemporaryProjects,
} from '../__tests__/kotlin-report-project.mts';

afterEach(removeTemporaryProjects);

describe('readJavaFindings with the kotlin preset: detekt, ktlint and ktfmt', () => {
  const bad = 'src/main/kotlin/demo/Bad.kt';
  it('turns the detekt report into schema-valid findings without line numbers in identity', () => {
    const findings = javaFindingsOf(projectWithKotlinReports(), { preset: 'kotlin' });
    const detekt = findings.filter((finding) => finding.tool === 'detekt');
    const parsed: unknown = parseAnalyzerReport({ findings }, 'kotlin');

    expect(withoutRouteFields(listOf(fieldOf(parsed, 'findings')).map(fieldsOf))).toEqual(findings);
    expect(
      detekt.map(({ rule, path: file, identity, classification }) => [
        rule,
        file,
        identity,
        classification,
      ]),
    ).toEqual([
      ...Array.from({ length: 6 }, (_, index) => [
        'detekt.style.MagicNumber',
        bad,
        `fp:nitpicker/subject=This expression contains a magic number. Consider defining it to a well named constant.${index === 0 ? '' : `#${String(index + 1)}`}`,
        'enforceable',
      ]),
      [
        'detekt.style.UnusedPrivateProperty',
        bad,
        'fp:nitpicker/subject=Private property `unused` is unused.',
        'enforceable',
      ],
    ]);
    expect(detekt[0]?.location).toEqual({ line: 6, column: 26 });
  });
  it('tells a project whose detekt config is left out how to use it', () => {
    const root = projectWithKotlinReports();
    const formatAdvice = kotlinFormatAdvice({
      ktfmtStyle: 'meta',
      detektIgnored: 'detekt.yml',
      ktfmtEditorconfig: false,
      editorconfigIgnored: false,
    });

    const findings = javaFindingsOf(root, { preset: 'kotlin', formatAdvice });

    expect(findings.find(({ rule }) => rule === 'detekt.style.MagicNumber')?.message).toBe(
      'This expression contains a magic number. Consider defining it to a well named constant. ' +
        'Nitpicker runs detekt without your detekt.yml (see the start of the run). ' +
        textOf(exceptionHint('detekt.style.MagicNumber', bad)),
    );
  });
  it('treats note-level detekt results as descriptive', () => {
    const root = projectWithKotlinReports();
    const at = { physicalLocation: { artifactLocation: { uri: bad }, region: { startLine: 3 } } };
    writeFileSync(
      path.join(rootReports(root), 'detekt.sarif'),
      JSON.stringify({
        runs: [
          {
            tool: { driver: { name: 'detekt' } },
            results: [
              {
                ruleId: 'detekt.style.ForbiddenComment',
                level: 'note',
                message: { text: 'Todo' },
                locations: [at],
              },
            ],
          },
        ],
      }),
    );

    expect(
      kotlinFindings(root, 'detekt').map(({ identity, classification }) => [
        identity,
        classification,
      ]),
    ).toEqual([['fp:nitpicker/subject=Todo', 'descriptive']]);
  });
  it('ends the message of a one-way rule with the allowed form and the exception route, keeping the identity', () => {
    const root = projectWithKotlinReports();
    writeFileSync(
      path.join(rootReports(root), 'detekt.sarif'),
      JSON.stringify({
        runs: [
          {
            tool: { driver: { name: 'detekt' } },
            results: [
              {
                ruleId: 'detekt.potential-bugs.UnsafeCallOnNullableType',
                level: 'warning',
                message: { text: 'Calling !! on a nullable type will throw.' },
                locations: [
                  {
                    physicalLocation: {
                      artifactLocation: { uri: bad },
                      region: { startLine: 3 },
                    },
                  },
                ],
              },
            ],
          },
        ],
      }),
    );

    const [finding] = kotlinFindings(root, 'detekt');

    expect(finding?.identity).toBe(
      'fp:nitpicker/subject=Calling !! on a nullable type will throw.',
    );
    expect(finding?.message).toBe(
      'Calling !! on a nullable type will throw. Handle null with `value ?: return`, `value?.let { ... }`, or `checkNotNull(value) { "why" }` when null is a bug. If this is intended, add {"rule":"detekt.potential-bugs.UnsafeCallOnNullableType","paths":["src/main/kotlin/demo/Bad.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });
  it('reports an inline suppression of a one-way rule, and of `unused` on a function with parameters, in a Kotlin source file', () => {
    const root = projectWithKotlinReports();
    writeFileSync(
      path.join(root, bad),
      `${KOTLIN_SOURCE}\n@Suppress("UnsafeCallOnNullableType", "unused")\nfun f(text: String?) = text!!.length\n`,
    );

    expect(
      kotlinFindings(root, 'detekt').filter(({ rule }) => rule === 'inline-suppression'),
    ).toEqual([
      {
        tool: 'detekt',
        rule: 'inline-suppression',
        path: bad,
        identity: 'suppress:UnsafeCallOnNullableType',
        message:
          'Suppressing "UnsafeCallOnNullableType" inline is not allowed. Fix the code the rule flags; to skip generated code, add it to "exclude" in nitpicker.config.json. If this is intended, add {"rule":"inline-suppression","paths":["src/main/kotlin/demo/Bad.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        allowedForm:
          'Fix the code the rule flags; to skip generated code, add it to "exclude" in nitpicker.config.json.',
        classification: 'enforceable',
      },
      {
        tool: 'detekt',
        rule: 'inline-suppression',
        path: bad,
        identity: 'suppress:unused',
        message:
          'Suppressing "unused" inline would hide an unused parameter. Remove the parameter, or use it; a name starting `ignored` or `unused` marks one a signature requires. When reflection or a framework calls it with that signature, remove the suppression and lift the rule for this path instead. If this is intended, add {"rule":"detekt.style.UnusedParameter","paths":["src/main/kotlin/demo/Bad.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        allowedForm:
          'Remove the parameter, or use it; a name starting `ignored` or `unused` marks one a signature requires.',
        classification: 'enforceable',
      },
    ]);
  });
  it('reports a handled catch that logs without the exception and tests without an assertion', () => {
    const root = projectWithKotlinReports({
      manifest: { kotlinTestSourceRoots: ['src/test/kotlin'] },
    });
    const test = 'src/test/kotlin/demo/BadTest.kt';
    writeFileSync(
      path.join(root, bad),
      `${KOTLIN_SOURCE}\nval log = LoggerFactory.getLogger(Bad::class.java)\nfun g() {\n  try { run() } catch (e: Exception) { log.error(e.message); throw IllegalStateException("failed") }\n}\n`,
    );
    mkdirSync(path.dirname(path.join(root, test)), { recursive: true });
    writeFileSync(
      path.join(root, test),
      'class BadTest {\n  @Test fun asserts() { assertEquals(1, one()) }\n  @Test fun helper() { prepare(); ensureReady() }\n  @Test fun forgot() { run() }\n}\n',
    );
    function rules(policy: object = {}): string[][] {
      return javaFindingsOf(root, { preset: 'kotlin', ...policy })
        .filter(({ tool }) => tool === 'detekt')
        .filter(({ rule }) =>
          ['catch-log-without-exception', 'test-without-assertion'].includes(rule),
        )
        .map(({ rule, path: file, identity }) => [rule, file, textOf(identity)]);
    }

    expect(rules()).toEqual([
      ['catch-log-without-exception', bad, 'catch-log:log.error'],
      ['test-without-assertion', test, 'test:helper'],
      ['test-without-assertion', test, 'test:forgot'],
    ]);
    expect(rules({ conventions: { 'kotlin.assertionHelpers': ['ensureReady'] } })).toEqual([
      ['catch-log-without-exception', bad, 'catch-log:log.error'],
      ['test-without-assertion', test, 'test:forgot'],
    ]);
  });
  describe('identity of a finding with a measured value', () => {
    const at = { physicalLocation: { artifactLocation: { uri: bad }, region: { startLine: 3 } } };
    function identitiesOf(messages: readonly string[]): (string | undefined)[] {
      const root = projectWithKotlinReports();
      writeFileSync(
        path.join(rootReports(root), 'detekt.sarif'),
        JSON.stringify({
          runs: [
            {
              tool: { driver: { name: 'detekt' } },
              results: messages.map((text) => ({
                ruleId: 'detekt.style.Measured',
                level: 'warning',
                message: { text },
                locations: [at],
              })),
            },
          ],
        }),
      );
      return kotlinFindings(root, 'detekt').map(({ identity }) => identity);
    }
    it.each([
      [
        'The function run is too long (64). The maximum length is 60.',
        'The function run is too long (63). The maximum length is 60.',
      ],
      [
        "Class 'Big' with '14' functions detected. Defined threshold inside classes is set to '11'",
        "Class 'Big' with '12' functions detected. Defined threshold inside classes is set to '11'",
      ],
      [
        'Function f has 3 return statements which exceeds the limit of 2.',
        'Function f has 2 return statements which exceeds the limit of 2.',
      ],
    ])('stays baselined when the value changes: %s', (before, after) => {
      expect(identitiesOf([before])).toEqual(identitiesOf([after]));
    });
    it('keeps names that end in digits apart', () => {
      expect(identitiesOf(['Private property `unused1` is unused.'])).not.toEqual(
        identitiesOf(['Private property `unused2` is unused.']),
      );
    });
  });
  it('reports each ktlint violation with its rule and line, and how to lift the rule', () => {
    const ktlint = kotlinFindings(projectWithKotlinReports(), 'ktlint');

    expect(
      ktlint.map(({ rule, path: file, identity, location, classification }) => ({
        rule,
        file,
        identity,
        line: location?.line,
        classification,
      })),
    ).toEqual([
      {
        rule: 'ktlint.standard:no-wildcard-imports',
        file: bad,
        identity: 'fp:nitpicker/subject=Wildcard import',
        line: 3,
        classification: 'enforceable',
      },
      {
        rule: 'ktlint.standard:indent',
        file: bad,
        identity: 'fp:nitpicker/subject=Unexpected indentation (#) (should be #)',
        line: 6,
        classification: 'enforceable',
      },
      {
        rule: 'ktlint.standard:indent',
        file: bad,
        identity: 'fp:nitpicker/subject=Unexpected indentation (#) (should be #)#2',
        line: 7,
        classification: 'enforceable',
      },
    ]);
    expect(ktlint[0]?.message).toBe(
      'Wildcard import. Run nitpicker --fix to apply the fixes ktlint has, or lift this rule with ktlint_standard_no-wildcard-imports = disabled in .editorconfig, which nitpicker reads only when ktlint lists "project" (see the start of the run). Not your formatter: set kotlin.formatter',
    );
    expect(ktlint[0]?.message).not.toContain('--format');
  });
  it('reports a file ktfmt wants changed and names the override', () => {
    const root = projectWithKotlinReports({ manifest: { kotlinFormatter: 'ktfmt' } });

    expect(kotlinFindings(root, 'ktfmt')).toEqual([
      {
        tool: 'ktfmt',
        rule: 'format',
        path: bad,
        identity: 'format',
        message:
          'File is not formatted with ktfmt. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand. Not your formatter: set kotlin.formatter',
        classification: 'enforceable',
      },
    ]);
    expect(kotlinFindings(root, 'ktlint')).toEqual([]);
  });
  it('reports no format finding for a list without files or without a formatter', () => {
    expect(
      kotlinFindings(
        projectWithKotlinReports({ formatList: '', manifest: { kotlinFormatter: 'ktfmt' } }),
        'ktfmt',
      ),
    ).toEqual([]);
    const none = projectWithKotlinReports({ manifest: { kotlinFormatter: 'none' } });
    expect(
      javaFindingsOf(none, { preset: 'kotlin' }).filter(({ tool }) =>
        ['ktlint', 'ktfmt'].includes(tool),
      ),
    ).toEqual([]);
  });
});

describe('a detekt report with parts left out', () => {
  it.each(['{}', '{"runs":[{}]}'])('has no findings when it reads %s', (text) => {
    const root = projectWithKotlinReports();
    writeFileSync(path.join(rootReports(root), 'detekt.sarif'), text);

    expect(kotlinFindings(root, 'detekt')).toEqual([]);
  });
});
