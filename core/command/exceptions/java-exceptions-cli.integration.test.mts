import { describe, expect, it } from 'vitest';
import { JAVA_TOOLS } from '../../../languages/java/catalog/gradle-presets.mts';
import { SHARED_EXCEPTION_RULES } from '../../../shared/policy.mts';
import { JAVA_SIZE_RULES } from '../../../shared/project-rules/size-rules.mts';
import { runCli as nitpickerCli } from '../../cli.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { commit } from '../../diff/git/test-support/git-repository.mts';
import { enforceableFindings, pickFields } from '../test-support/report-readers.mts';
import { useGradleFixtures } from '../java/test-support/java-cli-harness.mts';
import { loadLanguages } from '../../languages/language-table.mts';
import { rulesReportedBy } from '../../../shared/exceptions/presets/preset-rules.mts';

await loadLanguages(['java']);

const { gradleRepository, run } = useGradleFixtures(nitpickerCli);

describe('exceptions with "preset": "java"', () => {
  describe('exceptions for structure, CRAP and coverage findings', () => {
    const WIDE_SOURCE = [
      'package demo;',
      '',
      'public final class Wide {',
      '  int sum(int a, int b, int c, int d) {',
      '    return a + b + c + d;',
      '  }',
      '}',
      '',
    ].join('\n');
    const structureOf = (parameters: number) =>
      `${JSON.stringify([
        {
          file: 'src/main/java/demo/Wide.java',
          name: 'Wide.sum',
          start: 4,
          end: 6,
          lines: 3,
          statements: 1,
          maxControlNesting: 0,
          parameters,
          complexity: 1,
          signature: 'Wide.sum(int, int, int, int)',
        },
      ])}\n`;
    const structure = structureOf(4);
    const NARROW_SOURCE = WIDE_SOURCE.replace('int a, int b, int c, int d', 'int a, int b, int c');
    const jacoco =
      '<report name="demo"><package name="demo"><class name="demo/Wide" sourcefilename="Wide.java"><method name="sum" desc="(IIII)I" line="4"><counter type="LINE" missed="0" covered="3"/></method></class><sourcefile name="Wide.java"><line nr="4" mi="0" ci="3"/><counter type="LINE" missed="0" covered="3"/></sourcefile></package></report>';
    const configWith = (...exceptions: readonly object[]) =>
      `${JSON.stringify({ preset: 'java', exceptions })}\n`;
    const entry = (functionName?: string, rule = 'function-parameters-limit') => ({
      rule,
      paths: ['src/main/java/demo/Wide.java'],
      ...(functionName === undefined ? {} : { function: functionName }),
      reason: 'A reviewed reason.',
    });
    const change = (
      config: string,
      baseConfig = config,
      baseFiles: Readonly<Record<string, string>> = {},
    ) => {
      const root = gradleRepository({ 'nitpicker.config.json': baseConfig, ...baseFiles });
      writeFiles(root, {
        'nitpicker.config.json': config,
        'src/main/java/demo/Wide.java': WIDE_SOURCE,
        'structure.json': structure,
        'jacoco.xml': jacoco,
      });
      commit(root, 'add a wide method');
      return run(root);
    };

    it('names the entry that accepts a method over the parameter limit', async () => {
      const result = await change('{ "preset": "java" }\n');

      expect(result.exitCode, result.output.out + result.output.err).toBe(1);
      expect(
        pickFields(enforceableFindings(result.json('new-findings.json')), 'symbol', 'message'),
      ).toEqual([
        [
          'Wide.sum',
          'Wide.sum has 4 parameters; limit is 3. If this is intended, add {"rule":"function-parameters-limit","paths":["src/main/java/demo/Wide.java"],"function":"Wide.sum","reason":"..."} to "exceptions" in nitpicker.config.json.',
        ],
      ]);
    });

    it('lifts a method with an exception added in the same change', async () => {
      const result = await change(configWith(entry('Wide.sum')), '{ "preset": "java" }\n');

      expect(result.exitCode, result.output.out + result.output.err).toBe(0);
      expect(enforceableFindings(result.json('new-findings.json'))).toEqual([]);
    });

    it.each([
      ['the method', 'Wide.sum', 0],
      ['the path', undefined, 0],
      ['another method', 'product', 1],
    ])(
      'lifts the finding of a method that grows past the limit by %s only as far as the entry reaches',
      async (_: string, functionName: string | undefined, exitCode: number) => {
        const base = {
          'src/main/java/demo/Wide.java': NARROW_SOURCE,
          'structure.json': structureOf(3),
          'jacoco.xml': jacoco,
        };

        expect((await change(configWith(entry(functionName)), undefined, base)).exitCode).toBe(
          exitCode,
        );
      },
    );

    it('rejects an exception for a rule outside structure, CRAP and coverage', async () => {
      const result = await change(
        configWith(entry(undefined, 'UnusedPrivateField')),
        '{ "preset": "java" }\n',
      );

      expect(result.exitCode).toBe(2);
      expect(result.output.err).toBe(
        `nitpicker failed: nitpicker.config.json: "exceptions[0].rule" must name a finding as it is printed, "<tool>/<rule>" (for example "pmd/SpringConstructorInjection"), or one of ${rulesReportedBy('java', [...SHARED_EXCEPTION_RULES, ...JAVA_SIZE_RULES]).join(', ')}. Tools: ${JAVA_TOOLS.join(', ')}\n`,
      );
    });
  });
});
