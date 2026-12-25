import { describe, expect, it } from 'vitest';
import { stringMatching, toolNames } from '../test-support/report-readers.mts';
import type { PresetRun } from '../test-support/fixture-types.mts';
import { fieldOf, listOf, textOf } from '../../../shared/values/readers.mts';
import { runCli as nitpickerCli } from '../../cli.mts';
import { commit } from '../../diff/git/test-support/git-repository.mts';
import { kotlinConfig, useGradleFixtures } from './test-support/java-cli-harness.mts';
import { exceptionHint } from '../../../shared/rules/exceptions.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['java']);

const { kotlinRepository, run } = useGradleFixtures(nitpickerCli);

describe('nitpicker with "preset": "kotlin"', () => {
  const branchReport = (...lines: readonly (readonly [number, number, number])[]) =>
    `<report name="demo"><package name="demo"><sourcefile name="K.kt">${lines
      .map(
        ([nr, missed, covered]) =>
          `<line nr="${String(nr)}" mi="0" ci="1" mb="${String(missed)}" cb="${String(covered)}"/>`,
      )
      .join('')}</sourcefile></package></report>`;
  const pitReport = (className: string, sourceFile: string) =>
    `<mutations><mutation detected='false' status='SURVIVED'><sourceFile>${sourceFile}</sourceFile><mutatedClass>${className}</mutatedClass><mutatedMethod>fee</mutatedMethod><methodDescription>(I)I</methodDescription><lineNumber>3</lineNumber><mutator>org.pitest.mutationtest.engine.gregor.mutators.MathMutator</mutator><description>Replaced integer multiplication with division</description></mutation></mutations>`;
  const mutantsOf = (result: Pick<PresetRun, 'json'>) =>
    listOf(result.json('new-findings.json')).filter((entry) =>
      textOf(fieldOf(entry, 'rule')).startsWith('mutant-'),
    );
  const feeSource = 'package demo\n\nfun fee(weight: Int): Int = weight * 2\n';
  const surchargeSource = `${feeSource}\nfun surcharge(weight: Int): Int = if (weight > 10) 5 else 0\n\nval numbers = sequence {\n    yield(1)\n}\n`;
  it('passes when the change adds no finding and keeps the legacy detekt finding baselined', async () => {
    const root = kotlinRepository();
    writeFiles(root, {
      'src/main/java/demo/A.java': 'package demo;\n\n\n\npublic final class A {}\n',
    });
    commit(root, 'move only');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(toolNames(result.json('summary.json'))).toEqual(['kotlin', 'repository-hygiene']);
  });
  it('fails on a new detekt finding and reports it in text and SARIF', async () => {
    const root = kotlinRepository();
    writeFiles(root, { 'detekt.txt': 'Legacy magic number\nAdded magic number\n' });
    commit(root, 'add a detekt finding');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'detekt',
        rule: 'detekt.style.MagicNumber',
        path: 'src/main/kotlin/demo/K.kt',
        identity: 'fp:nitpicker/subject=Added magic number',
        message: `Added magic number. ${exceptionHint('detekt.style.MagicNumber', 'src/main/kotlin/demo/K.kt')}`,
        exception: {
          rule: 'detekt.style.MagicNumber',
          paths: ['src/main/kotlin/demo/K.kt'],
          reason: '...',
        },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        location: { line: 4 },
      },
    ]);
    expect(
      listOf(fieldOf(result.json('report.sarif'), 'runs')).flatMap((sarifRun) =>
        listOf(fieldOf(sarifRun, 'results')).map((entry) => fieldOf(entry, 'ruleId')),
      ),
    ).toEqual(['detekt/detekt.style.MagicNumber']);
  });
  it('fails on a newly violated ktlint rule of a project that uses ktlint, naming rule and exception', async () => {
    const root = kotlinRepository({ '.editorconfig': 'ktlint_code_style = ktlint_official\n' });
    writeFiles(root, { 'ktlint.txt': 'standard:no-wildcard-imports|Wildcard import\n' });
    commit(root, 'add a wildcard import');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'ktlint',
        rule: 'ktlint.standard:no-wildcard-imports',
        path: 'src/main/kotlin/demo/K.kt',
        identity: 'fp:nitpicker/subject=Wildcard import',
        location: { line: 3 },
        message:
          'Wildcard import. Run nitpicker --fix to apply the fixes ktlint has, or lift this rule with ktlint_standard_no-wildcard-imports = disabled in .editorconfig, which nitpicker reads only when ktlint lists "project" (see the start of the run). Not your formatter: set kotlin.formatter',
        classification: 'enforceable',
      },
    ]);
  });
  it('fails on a newly unformatted file with the configured ktfmt and names kotlin.formatter', async () => {
    const root = kotlinRepository({ 'nitpicker.config.json': kotlinConfig('ktfmt') });
    writeFiles(root, { 'kotlin-format.txt': 'src/main/kotlin/demo/K.kt\n' });
    commit(root, 'misformat a file');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'ktfmt',
        rule: 'format',
        path: 'src/main/kotlin/demo/K.kt',
        identity: 'format',
        message:
          'File is not formatted with ktfmt. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand. Not your formatter: set kotlin.formatter',
        classification: 'enforceable',
      },
    ]);
  });
  it('fails on a changed Kotlin branch no test takes and ignores generated ones', async () => {
    const root = kotlinRepository({
      'src/main/kotlin/demo/K.kt': feeSource,
      'jacoco.xml': branchReport(),
    });
    writeFiles(root, {
      'src/main/kotlin/demo/K.kt': surchargeSource,
      'jacoco.xml': branchReport([5, 1, 1], [7, 1, 1], [8, 1, 1]),
    });
    commit(root, 'add an untested branch');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'jacoco',
        rule: 'changed-branch-coverage',
        path: 'src/main/kotlin/demo/K.kt',
        identity: 'branch-source:ba1af4e1a45c346d',
        message:
          'Branch coverage is 50.00%; minimum is 95%. Add a test for each outcome it misses. To accept the file, add it to "exclude" in nitpicker.config.json.',
        allowedForm: 'Add a test for each outcome it misses.',
        classification: 'enforceable',
        anchor: { key: 'branch:branch-source:ba1af4e1a45c346d', requireUnchangedLine: true },
        location: { line: 5 },
        enclosingFunction: { name: 'surcharge', startLine: 5, endLine: 5 },
      },
    ]);
  });
  it('keeps an uncovered Kotlin branch baselined while its line is unchanged', async () => {
    const root = kotlinRepository({
      'src/main/kotlin/demo/K.kt': surchargeSource,
      'jacoco.xml': branchReport([5, 1, 1]),
    });
    writeFiles(root, { 'src/main/kotlin/demo/K.kt': `// moved\n${surchargeSource}` });
    writeFiles(root, { 'jacoco.xml': branchReport([6, 1, 1]) });
    commit(root, 'insert a line above it');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
  });
  it('fails a surviving mutant in a Kotlin class like one in a Java class', async () => {
    const root = kotlinRepository({ 'src/main/kotlin/demo/K.kt': feeSource });
    writeFiles(root, { 'mutations.xml': pitReport('demo.KKt', 'K.kt') });
    commit(root, 'a mutant survives');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(mutantsOf(result)).toEqual([
      {
        tool: 'pit',
        rule: 'mutant-survived',
        path: 'src/main/kotlin/demo/K.kt',
        identity: 'KKt|fee(I)I|MathMutator|Replaced integer multiplication with division#1',
        message: [
          'Survived MathMutator: Replaced integer multiplication with division:',
          'no test fails when this code changes. Add an assertion that would.',
          'If no input can tell the two apart (a compareTo boundary, a discarded lambda return,',
          'a field set to the value it already has, a redundant trim() or sorted()),',
          'simplify the code so this mutant disappears.',
          'If this is intended, add {"rule":"mutant-survived","paths":["src/main/kotlin/demo/K.kt"],' +
            '"function":"KKt.fee","reason":"..."} to "exceptions" in nitpicker.config.json.',
        ].join(' '),
        allowedForm:
          'Add an assertion that would. If no input can tell the two apart (a compareTo boundary, a discarded lambda return, a field set to the value it already has, a redundant trim() or sorted()), simplify the code so this mutant disappears.',
        exception: {
          rule: 'mutant-survived',
          paths: ['src/main/kotlin/demo/K.kt'],
          function: 'KKt.fee',
          reason: '...',
        },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'KKt#fee(I)I',
        anchor: {
          key: stringMatching(/^mutant:MathMutator\|/u),
          requireUnchangedLine: true,
        },
        location: { line: 3 },
        enclosingFunction: { name: 'fee', startLine: 3, endLine: 3 },
      },
    ]);
  });
  it('leaves out the mutants of code the Kotlin compiler generated', async () => {
    const root = kotlinRepository({ 'src/main/kotlin/demo/K.kt': feeSource });
    const generated = pitReport('demo.KKt', 'K.kt')
      .replace(
        'Replaced integer multiplication with division',
        'removed call to kotlin/ResultKt::throwOnFailure',
      )
      .replace('<mutatedMethod>fee<', '<mutatedMethod>invokeSuspend<');
    writeFiles(root, { 'mutations.xml': generated });
    commit(root, 'a generated mutant survives');

    const result = await run(root);

    expect(result.exitCode, result.output.out + result.output.err).toBe(0);
    expect(mutantsOf(result)).toEqual([]);
  });

  it('still fails a surviving mutant in a Java class of a Kotlin project', async () => {
    const root = kotlinRepository();
    writeFiles(root, { 'mutations.xml': pitReport('demo.A', 'A.java') });
    commit(root, 'a Java mutant survives');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(mutantsOf(result)).toEqual([
      {
        tool: 'pit',
        rule: 'mutant-survived',
        path: 'src/main/java/demo/A.java',
        identity: 'A|fee(I)I|MathMutator|Replaced integer multiplication with division#1',
        message:
          'Survived MathMutator: Replaced integer multiplication with division: no test fails when this code changes. Add an assertion that would. If no input can tell the two apart (a compareTo boundary, a discarded lambda return, a field set to the value it already has, a redundant trim() or sorted()), simplify the code so this mutant disappears. If this is intended, add {"rule":"mutant-survived","paths":["src/main/java/demo/A.java"],"function":"A.fee","reason":"..."} to "exceptions" in nitpicker.config.json.',
        allowedForm:
          'Add an assertion that would. If no input can tell the two apart (a compareTo boundary, a discarded lambda return, a field set to the value it already has, a redundant trim() or sorted()), simplify the code so this mutant disappears.',
        exception: {
          rule: 'mutant-survived',
          paths: ['src/main/java/demo/A.java'],
          function: 'A.fee',
          reason: '...',
        },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'A#fee(I)I',
        anchor: {
          key: stringMatching(/^mutant:MathMutator\|/u),
          requireUnchangedLine: true,
        },
        location: { line: 3 },
      },
    ]);
  });
});
