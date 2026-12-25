import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import { parseAnalyzerReport } from '../../../../../../core/diff/comparison/finding-schema.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { readKotlinReviewFindings } from '../review-findings.mts';
import { testMethod } from '../test-support/facts.mts';
import { file, fn, klass, testFile, wait } from '../test-support/loose-facts.mts';
import { crashContained } from './rule-crash.mts';

const { temporaryRoot } = useGitFixtures();

function findingsWith(files: unknown[]): readonly unknown[] {
  const root = temporaryRoot('nitpicker-kotlin-crash-');
  const reportRoot = path.join(root, 'build/nitpicker');
  mkdirSync(reportRoot, { recursive: true });
  writeFileSync(
    path.join(reportRoot, 'kotlin-facts.json'),
    JSON.stringify({ design: { modules: [], types: [], callables: [] }, files }),
  );
  const context = { reportRoot, projectRoot: root, manifest: {} };
  return listOf(Reflect.apply(readKotlinReviewFindings, undefined, [context]));
}

describe('a Kotlin rule that crashes', () => {
  it('keeps the findings of the other rules and reports the crash as a tool error', () => {
    const findings = findingsWith([
      Object.assign(file(), { handlers: [null] }),
      testFile({
        classes: [klass('SampleTest')],
        functions: [testMethod(), fn('helper')],
        waits: [wait('sleep')],
      }),
    ]);
    const kinds = findings.map((finding) =>
      [fieldOf(finding, 'rule'), fieldOf(finding, 'classification')].join(' '),
    );
    const messages = findings.map((finding) => textOf(fieldOf(finding, 'message'))).join(' ');

    expect(kinds.toSorted()).toEqual(['FixedSleepInTest enforceable', 'internal-error tool-error']);
    expect(messages.match(/so its [\w ]+ checks did not run/gu)).toEqual([
      'so its swallowed handler checks did not run',
    ]);
    expect(() => parseAnalyzerReport({ findings }, 'kotlin')).not.toThrow();
  });

  it('does not contain an error that is not a bug in a rule', () => {
    expect(() =>
      crashContained('source', () => {
        throw new Error('the report is missing');
      }),
    ).toThrow('the report is missing');
  });
});
