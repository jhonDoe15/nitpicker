import {
  TYPECHECK_FAILED_SKIPPED_RULE,
  TESTS_FAILED_SKIPPED_RULE,
} from '../../../../../../shared/rules/finding-parts.mts';
import { TROUBLESHOOTING_ANCHORS } from '../../../../../../shared/messages/troubleshooting.mts';

const INITIAL_TEST_RUN_FAILED_PATTERN =
  /failed tests in the initial test run|Something went wrong in the initial test run/u;

const NO_TESTS_EXECUTED_PATTERN = /No tests were executed/u;
const SUITES_FAILED_PATTERN = /\bFailed Suites\b|\bTest Files\s+\d+ failed\b|^\s*FAIL\s/mu;
const FILES_NOT_LOADED_PATTERN = /Error collecting tests|Failed to load|Failed to resolve import/u;
const NO_TESTS_RULE = 'mutation-no-tests';
const NO_TESTS_MESSAGE =
  'mutation ran no tests: Stryker found no test to execute. Check that the runner config (include or testFiles) matches the test files.';

const DRY_RUN_TYPECHECK_FAILED_PATTERN = /Typescript error\(s\) found in dry run compilation/u;

// Stryker logs "One or more tests failed in the initial test run:" and then one
// "\t<test name>" line per failing test, each followed by "\t\t<failure message>".
const FAILED_TESTS_BLOCK_PATTERN =
  /One or more tests failed in the initial test run:\r?\n((?:\t.*(?:\r?\n|$))*)/u;
const MAX_NAMED_FAILED_TESTS = 5;

function failedTestNames(errorMessage: string): string[] {
  const block = FAILED_TESTS_BLOCK_PATTERN.exec(errorMessage)?.[1] ?? '';
  return block
    .split(/\r?\n/u)
    .filter((line) => /^\t(?!\t)\S/u.test(line))
    .map((line) => line.trim());
}

// Names the tests that failed only under Stryker, so the finding does not send the reader to
// coverage findings for tests that pass in the normal run.
function withFailedTestNames(message: string, errorMessage: string): string {
  const names = failedTestNames(errorMessage);
  if (names.length === 0) {
    return message;
  }
  const shown = names.slice(0, MAX_NAMED_FAILED_TESTS).join('; ');
  const more =
    names.length > MAX_NAMED_FAILED_TESTS
      ? `; and ${names.length - MAX_NAMED_FAILED_TESTS} more`
      : '';
  return `${message} Failing in Stryker's initial run: ${shown}${more}. If they pass in the coverage run, they depend on files the Stryker sandbox does not copy (for example a symlinked node_modules or generated reports).`;
}

type Skip = { readonly message: string; readonly anchor?: string };

type SkipFinding = {
  readonly rule: string;
  readonly message: string;
  readonly anchor: string | undefined;
};

const SKIPS: Readonly<Record<'head' | 'base', { readonly typecheck: Skip; readonly tests: Skip }>> =
  {
    head: {
      typecheck: {
        message:
          'mutation skipped: the project does not type-check under the mutation checker configuration (see differential typescript-typecheck findings)',
      },
      tests: {
        message: 'mutation skipped: tests fail (see coverage findings)',
      },
    },
    base: {
      typecheck: {
        message:
          'mutation skipped: the base commit does not type-check, so its mutants cannot be compared. Fix the base first; a missing @types/node is the usual cause.',
        anchor: TROUBLESHOOTING_ANCHORS.baseDoesNotTypeCheck,
      },
      tests: {
        message:
          'mutation skipped: the base commit fails its own tests, so its mutants are unknown there.',
        anchor: TROUBLESHOOTING_ANCHORS.baseTestsFail,
      },
    },
  };

function testFilesFailed(errorMessage: string): boolean {
  return SUITES_FAILED_PATTERN.test(errorMessage) || FILES_NOT_LOADED_PATTERN.test(errorMessage);
}

export function mutationSkipFor(
  errorMessage: string,
  snapshot: 'head' | 'base' = 'head',
): SkipFinding | undefined {
  const skips = SKIPS[snapshot];
  if (DRY_RUN_TYPECHECK_FAILED_PATTERN.test(errorMessage)) {
    return { rule: TYPECHECK_FAILED_SKIPPED_RULE, anchor: undefined, ...skips.typecheck };
  }
  const testsFailed =
    INITIAL_TEST_RUN_FAILED_PATTERN.test(errorMessage) ||
    (NO_TESTS_EXECUTED_PATTERN.test(errorMessage) && testFilesFailed(errorMessage));
  if (testsFailed) {
    return {
      rule: TESTS_FAILED_SKIPPED_RULE,
      anchor: undefined,
      ...skips.tests,
      message: withFailedTestNames(skips.tests.message, errorMessage),
    };
  }
  return NO_TESTS_EXECUTED_PATTERN.test(errorMessage)
    ? { rule: NO_TESTS_RULE, message: NO_TESTS_MESSAGE, anchor: undefined }
    : undefined;
}
