import { chmodSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { engineFailureFindings } from '../../../../../shared/engine/notices/engine-notices.mts';
import { collectEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { reviewRuleFindings } from '../../../builds/typed/source-rules.mts';
import {
  COPY_PASTED_TEST_RULE,
  FIXED_DELAY_RULE,
  MAX_VALUE_RULE,
} from '../../../catalog/rules/review-rule-names.mts';
import { PROJECT, useTempProjects } from '../test-support/temp-projects.mts';
import { ENGINE_REVIEW_RULES, reviewRows } from './review-rows.mts';

const projectWith = useTempProjects('nitpicker-review-rows-');
const SUM = 'class A { int f(int from) { return Math.min(from + Integer.MAX_VALUE, 3); } }\n';
const COPIES = `class AT {\n${['a', 'b', 'c'].map((name, index) => `@Test void ${name}() { f(${String(index)}); }`).join('\n')}\n}\n`;
const FILES = { 'src/main/java/A.java': SUM, 'src/test/java/AT.java': COPIES };
const options = { projects: [PROJECT], kotlin: false, policy: {} };

describe('the rows of the source rules', () => {
  it('come from the main or the test files, as the rule reads them', () => {
    const root = projectWith(FILES);
    const rows = reviewRows(root, options, [MAX_VALUE_RULE, COPY_PASTED_TEST_RULE]);
    expect(rows.map(({ rule, file, line }) => [rule, file, line])).toEqual([
      [MAX_VALUE_RULE, 'src/main/java/A.java', 1],
      [COPY_PASTED_TEST_RULE, 'src/test/java/AT.java', 4],
    ]);
  });

  it('leave out the files the policy excludes', () => {
    const root = projectWith(FILES);
    const policy = { exclude: ['src/**'] };
    expect(reviewRows(root, { ...options, policy }, ENGINE_REVIEW_RULES)).toEqual([]);
  });

  it('are none, without a notice, for a project without sources', () => {
    const root = projectWith({ 'README.md': 'Nothing here.\n' });
    const { value, notices } = collectEngineNotices(() =>
      reviewRows(root, options, [FIXED_DELAY_RULE]),
    );
    expect(value).toEqual([]);
    expect(notices).toEqual([]);
  });
});

describe('the source rules with the engine off', () => {
  it('say that they did not run', () => {
    const root = projectWith(FILES);
    const policy = { engineSetting: 'off' };
    const projects = [{ ...PROJECT, reportRoot: root }];
    const { value, notices } = collectEngineNotices(() =>
      reviewRuleFindings(root, { ...options, projects, policy }),
    );
    expect(value).toEqual([]);
    expect(notices.map(({ step, tool, failed }) => [step, tool, failed])).toEqual([
      ['java-review', 'pmd', false],
    ]);
  });
});

describe.skipIf(process.platform === 'win32')('the source rules on an engine that breaks', () => {
  const row = '{"rule":"MaxValueOverflow","file":"src/main/java/A.java","line":1,"data":{}}';

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it.each([
    ['stops with an error', 'exit 3'],
    ['is killed after some rows', `echo '${row}' > "$5"; kill -9 $$`],
    ['writes half a row', `echo '${row.slice(0, 40)}' > "$5"`],
    ['writes nothing', 'exit 0'],
  ])('report no findings but a tool error when it %s', (_, script) => {
    const root = projectWith({ ...FILES, engine: `#!/bin/sh\n${script}\n` });
    chmodSync(path.join(root, 'engine'), 0o755);
    vi.stubEnv('NITPICKER_ENGINE', path.join(root, 'engine'));
    const { value, notices } = collectEngineNotices(() =>
      reviewRows(root, options, ENGINE_REVIEW_RULES),
    );
    expect(value).toEqual([]);
    expect(
      engineFailureFindings(notices).map(({ tool, classification }) => [tool, classification]),
    ).toEqual([['pmd', 'tool-error']]);
  });
});
