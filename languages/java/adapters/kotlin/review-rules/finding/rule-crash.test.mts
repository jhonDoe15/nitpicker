import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { parseAnalyzerReport } from '../../../../../../core/diff/comparison/finding-schema.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { readKotlinReviewFindings } from '../review-findings.mts';
import { testMethod } from '../test-support/facts.mts';
import { file, fn, klass, testFile, wait } from '../test-support/loose-facts.mts';
import { crashContained } from './rule-crash.mts';

const temporaryRoots: string[] = [];

afterEach(() => {
  for (const root of temporaryRoots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function findingsWith(files: unknown[]): readonly unknown[] {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-crash-'));
  temporaryRoots.push(root);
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
      file({ handlers: [null as never] }),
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

    expect(kinds.sort()).toEqual(['FixedSleepInTest enforceable', 'internal-error tool-error']);
    expect(messages).toContain(
      'Internal error in the kotlin analyzer, so its swallowed handler checks did not run',
    );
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
