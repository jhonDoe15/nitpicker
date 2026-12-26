import { KOTLIN_EXCEPTION_RULES } from '../../../languages/java/catalog/kotlin/rules/kotlin-rule-list.mts';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import { JAVA_TOOLS } from '../../../languages/java/catalog/gradle-presets.mts';
import { commit } from '../../diff/git/test-support/git-repository.mts';
import { kotlinConfig, useGradleFixtures } from './test-support/java-cli-harness.mts';
import { exceptionHint } from '../../../shared/rules/exceptions.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['java']);

const { kotlinRepository, run } = useGradleFixtures(nitpickerCli);

describe('nitpicker with "preset": "kotlin" configuration', () => {
  describe('exceptions for one-way rules', () => {
    const callRule = 'detekt.style.ForbiddenMethodCall';
    const forbidden =
      'The method `kotlinx.coroutines.runBlocking` has been forbidden: Make the caller `suspend` (`suspend fun main()` for an entry point) and use `coroutineScope { ... }` for concurrent work. In a test, use `runTest`.';
    const withExceptions = (exceptions: readonly object[]) =>
      `${JSON.stringify({ preset: 'kotlin', exceptions })}\n`;
    const exception = {
      rule: callRule,
      paths: ['src/main/kotlin/demo/K.kt'],
      reason: 'The entry point blocks on its coroutine.',
    };
    const added = {
      'detekt.txt': `Legacy magic number\n${callRule} :: ${forbidden}\n`,
    };
    it('fails a new finding of a one-way rule and hands it the allowed form and the exception route', async () => {
      const root = kotlinRepository();
      writeFiles(root, added);
      commit(root, 'add a forbidden call');

      const result = await run(root);

      expect(result.exitCode, result.text).toBe(1);
      expect(result.json('new-findings.json')).toEqual([
        {
          tool: 'detekt',
          rule: callRule,
          path: 'src/main/kotlin/demo/K.kt',
          identity: `fp:nitpicker/subject=${forbidden}`,
          location: { line: 4 },
          message: `${forbidden} ${exceptionHint(callRule, 'src/main/kotlin/demo/K.kt')}`,
          exception: { rule: callRule, paths: ['src/main/kotlin/demo/K.kt'], reason: '...' },
          exceptionList: 'exceptions',
          classification: 'enforceable',
        },
      ]);
    });
    it('passes the same change when nitpicker.config.json lists an exception for the path', async () => {
      const root = kotlinRepository({ 'nitpicker.config.json': withExceptions([exception]) });
      writeFiles(root, added);
      commit(root, 'add a forbidden call');

      const result = await run(root);

      expect(result.exitCode, result.text).toBe(0);
    });
    it('does not lift the rule for another path', async () => {
      const other = { ...exception, paths: ['src/main/kotlin/other/**'] };
      const root = kotlinRepository({ 'nitpicker.config.json': withExceptions([other]) });
      writeFiles(root, added);
      commit(root, 'add a forbidden call');

      const result = await run(root);

      expect(result.exitCode, result.text).toBe(1);
    });
    it('rejects an exception for a rule that no kotlin finding prints', async () => {
      const root = kotlinRepository({
        'nitpicker.config.json': withExceptions([{ ...exception, rule: 'MagicNumber' }]),
      });

      const result = await run(root);

      expect(result.exitCode).toBe(2);
      expect(result.output.err).toBe(
        `nitpicker failed: nitpicker.config.json: "exceptions[0].rule" is "MagicNumber", which is not a rule with exceptions. Write the rule as the finding prints it; rules with exceptions for the kotlin preset: detekt.<ruleset>.<Rule>, ${KOTLIN_EXCEPTION_RULES.join(', ')}, and, for the Java sources of the project, a finding as it is printed, "<tool>/<rule>" (for example "pmd/UnusedPrivateField"; tools: ${JAVA_TOOLS.join(', ')})\n`,
      );
    });
  });
  it.each([undefined, 'none'])(
    'runs no format check for a project without a detected formatter (kotlin.formatter %s)',
    async (formatter) => {
      const root = kotlinRepository({ 'nitpicker.config.json': kotlinConfig(formatter) });
      writeFiles(root, {
        'ktlint.txt': 'standard:no-wildcard-imports|Wildcard import\n',
        'kotlin-format.txt': 'src/main/kotlin/demo/K.kt\n',
      });
      commit(root, 'violate every formatter');

      const result = await run(root);

      expect(result.exitCode, result.text).toBe(0);
    },
  );
  it('reports a raised legacy allowance under the kotlin analyzer', async () => {
    const inventory = (count: number) =>
      `${JSON.stringify({
        sites: [
          {
            file: 'src/main/kotlin/demo/K.kt',
            rule: 'detekt.style.MagicNumber',
            source: 'fp:nitpicker/subject=Legacy magic number',
            count,
          },
        ],
      })}\n`;
    const root = kotlinRepository({ 'nitpicker.legacy.json': inventory(1) });
    writeFiles(root, { 'nitpicker.legacy.json': inventory(2) });
    commit(root, 'raise the allowance');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'kotlin',
        rule: 'baseline-expansion',
        path: 'src/main/kotlin/demo/K.kt',
        identity: 'site:fbe5622ec73235ebeafafa81',
        message: 'Legacy allowance increased from 1 to 2 for detekt.style.MagicNumber',
        classification: 'enforceable',
      },
    ]);
  });
});
