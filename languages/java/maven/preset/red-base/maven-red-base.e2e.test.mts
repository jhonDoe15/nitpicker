import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { runJavaDiff } from '../../../adapters/java-diff.mts';
import { commitBranch, runGitIn, summarize } from '../../../adapters/test-support/gradle-e2e.mts';
import {
  withoutRunNotes,
  gateRedBase,
} from '../../../adapters/red-base/test-support/red-base-cases.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { testsFailOnBase } from '../../../../../shared/rules/finding-parts.mts';
import { linkSentence } from '../../../../../shared/messages/test-support/link-sentence.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';
import { TESTS_FAILED_RULE } from '../../../../../shared/rules/finding-parts.mts';

await loadLanguages(['java']);

const maven = process.env['NITPICKER_MAVEN'];
const gradleFixture = path.join(import.meta.dirname, '../../../adapters/fixtures/gradle-project');
const pom = path.join(import.meta.dirname, '../../fixtures/single');
const TEST_PATH = 'src/test/java/demo/GreeterTest.java';

const BAD = `package demo;

public final class Bad {
  public String decode(byte[] bytes) {
    try {
      Integer.parseInt("x");
    } catch (NumberFormatException e) {
    }
    return new String(bytes);
  }
}
`;

function createRedBaseRepository() {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-red-base-e2e-'));
  cpSync(gradleFixture, root, { recursive: true });
  cpSync(pom, root, { recursive: true });
  for (const name of ['build.gradle', 'settings.gradle']) {
    rmSync(path.join(root, name));
  }
  const passing = readFileSync(path.join(root, TEST_PATH), 'utf8');
  writeFileSync(path.join(root, '.gitignore'), 'target/\n');
  writeFileSync(path.join(root, 'nitpicker.config.json'), '{ "preset": "java" }\n');
  writeFileSync(path.join(root, TEST_PATH), passing.replace('"Hello, Ada!"', '"Hi, Ada!"'));
  runGitIn(root, 'init', '-q', '-b', 'main');
  runGitIn(root, 'add', '-A');
  runGitIn(root, 'commit', '-q', '-m', 'main');
  commitBranch(root, 'repaired', { [TEST_PATH]: passing });
  commitBranch(root, 'repaired-with-violation', {
    [TEST_PATH]: passing,
    'src/main/java/demo/Bad.java': BAD,
  });
  commitBranch(root, 'still-red', {
    'src/main/java/demo/Extra.java': 'package demo;\n\nfinal class Extra {}\n',
  });
  return root;
}

function diffOf(root: string, branch: string) {
  runGitIn(root, 'checkout', '-q', branch);
  return runJavaDiff({
    repositoryRoot: root,
    requestedBaseRef: 'main',
    maven,
    policy: { preset: 'java' },
  });
}

describe.skipIf(process.env['NITPICKER_JAVA_E2E'] !== '1')(
  'Java preset on a Maven base whose tests fail',
  () => {
    let root: string;

    beforeAll(() => {
      root = createRedBaseRepository();
    });

    afterAll(() => {
      rmSync(root, { recursive: true, force: true });
    });

    it('does not block a change that repairs the failing base tests', () => {
      const result = diffOf(root, 'repaired');

      expect({
        failed: result.failed,
        newEnforceable: summarize(result.newEnforceable),
        notes: listOf(result['notes']).map((note) => ({
          tool: fieldOf(note, 'tool'),
          rule: fieldOf(note, 'rule'),
          message: fieldOf(note, 'message'),
        })),
      }).toEqual({
        failed: false,
        newEnforceable: [],
        notes: [
          {
            tool: 'java',
            rule: TESTS_FAILED_RULE,
            message: `${testsFailOnBase([
              'demo.GreeterTest.greetsByName: expected: <Hi, Ada!> but was: <Hello, Ada!>',
            ])}\n${String(linkSentence('baseTestsFail'))}`,
          },
        ],
      });
    });

    it('passes the repairing change through the command line and records the failing base as a note', async () => {
      const result = await gateRedBase({
        root,
        branch: 'repaired',
        base: 'main',
        environment: { ...process.env, NITPICKER_MAVEN: maven },
      });

      expect({
        exitCode: result.exitCode,
        toolErrors: result.json('tool-errors.json'),
        notes: withoutRunNotes(result.json('notes.json')),
      }).toEqual({
        exitCode: 0,
        toolErrors: [],
        notes: [
          {
            tool: 'java',
            snapshot: 'base',
            rule: TESTS_FAILED_RULE,
            path: '.',
            message: `${testsFailOnBase([
              'demo.GreeterTest.greetsByName: expected: <Hi, Ada!> but was: <Hello, Ada!>',
            ])}\n${String(linkSentence('baseTestsFail'))}`,
          },
        ],
      });
    });

    it('still fails a new violation next to a failing base', () => {
      const result = diffOf(root, 'repaired-with-violation');

      expect({ failed: result.failed, newEnforceable: summarize(result.newEnforceable) }).toEqual({
        failed: true,
        newEnforceable: [
          'errorprone DefaultCharset Bad.java',
          'errorprone EmptyCatch Bad.java',
          'pit mutant-nocoverage Bad.java',
        ],
      });
    });

    it('fails a head whose tests still fail with a tests error', () => {
      const result = diffOf(root, 'still-red');
      const errors = result.newFindings.filter(
        ({ classification }) => classification === 'tool-error',
      );

      expect([result.failed, errors.map(({ tool, rule }) => `${tool} ${rule}`)]).toEqual([
        true,
        ['tests tests-failed'],
      ]);
      const [summary, ...tests] = (errors[0]?.message ?? '').split('\n');
      expect(summary).toMatch(
        /^\d+ tests? fails?[^;]*; coverage, CRAP and mutation were skipped[^,]*, the other checks ran\. Fix[^:]+:$/u,
      );
      expect(tests.length > 0 && tests.every((line) => /^ {2}\S/u.test(line))).toBe(true);
    });
  },
);
