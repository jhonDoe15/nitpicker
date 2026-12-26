import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import {
  commitBranch,
  createWorkspace,
  gate,
  committedRepository,
  newFindings,
  newMessages,
  removeWorkspace,
  toolErrors,
} from '../../../../../core/test-support/gate-repository.mts';
import {
  BASE_FILES,
  BRANCHY,
  DISCOUNT,
  DISCOUNT_HALF_TEST,
  DISCOUNT_PANIC_TEST,
  DISCOUNT_TEST,
  UNTESTED_LEGACY,
  twice,
  twiceTest,
} from '../test-support/go-fixtures.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['go']);

const goE2eEnabled = process.env['NITPICKER_GO_E2E'] === '1';
const EXCEPTION = {
  rule: 'changed-branch-coverage',
  paths: ['shop/discount.go'],
  function: 'Discount',
  reason: 'fixture',
};

describe.skipIf(!goE2eEnabled)('Go preset coverage and CRAP end to end', () => {
  let workspace: string;
  let project: string;
  beforeAll(() => {
    workspace = createWorkspace();
    project = committedRepository(workspace, {
      ...BASE_FILES,
      'shop/fee.go': UNTESTED_LEGACY,
      'shop/twice.go': twice(1),
      'shop/twice_test.go': twiceTest('true, false', 'true, true'),
    });
    commitBranch(project, 'half-tested', {
      'shop/discount.go': DISCOUNT,
      'shop/discount_test.go': DISCOUNT_HALF_TEST,
    });
    commitBranch(project, 'tested', {
      'shop/discount.go': DISCOUNT,
      'shop/discount_test.go': DISCOUNT_TEST,
    });
    commitBranch(project, 'excepted', {
      'shop/discount.go': DISCOUNT,
      'shop/discount_test.go': DISCOUNT_HALF_TEST,
      'nitpicker.config.json': JSON.stringify({
        preset: 'go',
        disable: ['mutation'],
        exceptions: [EXCEPTION],
      }),
    });
    commitBranch(project, 'branchy', { 'shop/size.go': BRANCHY });
    commitBranch(project, 'twice', {
      'shop/twice.go': twice(0),
      'shop/twice_test.go': twiceTest('false, true', 'true, false'),
    });
    commitBranch(project, 'panicking', {
      'shop/discount.go': DISCOUNT,
      'shop/discount_test.go': DISCOUNT_PANIC_TEST,
    });
  });
  afterAll(() => {
    removeWorkspace(workspace);
  });

  it('fails a changed branch whose outcome no test takes, naming the outcome', async () => {
    const result = await gate(project, 'half-tested');
    expect(toolErrors(result)).toEqual([]);
    expect(newFindings(result)).toEqual(['coverage/changed-branch-coverage shop/discount.go']);
    expect(newMessages(result)).toEqual([
      'Branch coverage is 50.00%; minimum is 95%. Not taken: the if body (line 4). Test it, or remove it if it can\'t happen. If this is intended, add {"rule":"changed-branch-coverage","paths":["shop/discount.go"],"function":"Discount","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
    expect(result.exitCode).toBe(1);
  });

  it('passes fully tested code next to an untested legacy async function', async () => {
    const result = await gate(project, 'tested');
    expect(toolErrors(result)).toEqual([]);
    expect(newFindings(result)).toEqual([]);
    expect(result.exitCode).toBe(0);
  });

  it('lifts a branch finding with a per-async function exception', async () => {
    expect(newFindings(await gate(project, 'excepted'))).toEqual([]);
  });

  it('fails an untested branchy async function on its CRAP score and on each branch', async () => {
    const result = await gate(project, 'branchy');
    expect(newFindings(result)).toEqual([
      'coverage/changed-branch-coverage shop/size.go',
      'crap/crap-score-limit shop/size.go',
    ]);
    expect(newMessages(result)).toEqual([
      'Branch coverage is 0.00%; minimum is 95%. Not taken: case weight > 100 (line 5); case weight > 50 (line 7); case weight > 10 (line 9); case weight > 0 (line 11); no case matching. Test it, or remove it if it can\'t happen. If this is intended, add {"rule":"changed-branch-coverage","paths":["shop/size.go"],"function":"Size","reason":"..."} to "exceptions" in nitpicker.config.json.',
      'Size has CRAP 30.00; score must be below 9. Test its uncovered branches, or split a branchy part into its own function. If this is intended, add {"rule":"crap-score-limit","paths":["shop/size.go"],"function":"Size","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });

  it('fails a repeated branch that loses a test on an unchanged line, not the legacy one', async () => {
    const result = await gate(project, 'twice');
    expect(newFindings(result)).toEqual(['coverage/changed-branch-coverage shop/twice.go']);
    expect(newMessages(result)).toEqual([
      'Branch coverage is 50.00%; minimum is 95%. Not taken: the if body (line 7). Test it, or remove it if it can\'t happen. If this is intended, add {"rule":"changed-branch-coverage","paths":["shop/twice.go"],"function":"Twice","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
    expect(result.exitCode).toBe(1);
  });

  it('measures no coverage in a package whose test binary crashed, since it wrote no profile', async () => {
    const result = await gate(project, 'panicking');
    expect(toolErrors(result)).toEqual(['tests/tests-failed .']);
    expect(newFindings(result)).toEqual([]);
  });
});
