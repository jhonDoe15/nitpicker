import { PROJECT_CHECK_RULE_IDS } from '../../project-rules/families/project-check-rules.mts';
import { TYPESCRIPT_FILE } from '../../patterns/file-patterns.mts';
import type { Finding } from '../../values/findings.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import { singleRuleFindings, type ProjectCheckRequest } from './engine-rule-findings.mts';

const SCRIPTS = /./u;
const RENDERING = /\.[jt]sx$/u;

const CHECKS = [
  {
    rule: PROJECT_CHECK_RULE_IDS.listItemFetch,
    label: 'the check for list rows that fetch their own data',
    unchecked: 'List rows that send a request each',
    reads: RENDERING,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.undefinedClientEnv,
    label: 'the check for environment variables that browser code cannot read',
    unchecked: 'Environment variables that are undefined in the browser',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.stalePropCopy,
    label: 'the check for components that keep a prop their parent has replaced',
    unchecked: 'State that keeps the first value of a prop',
    reads: RENDERING,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.lossyJsonType,
    label: 'the check for types that JSON cannot hold',
    unchecked: 'Dates, maps and sets in the types of JSON values',
    reads: TYPESCRIPT_FILE,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.failedReadAsEmpty,
    label: 'the check for failed reads that look like nothing found',
    unchecked: 'Failed reads that later code takes for nothing found',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.rescannedStreamText,
    label: 'the check for messages that are read again for every chunk',
    unchecked: 'Streamed messages that are searched or copied again for every chunk',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.workOutlivesTimeout,
    label: 'the check for work that does harm after its timeout',
    unchecked: 'Work that goes on after its timeout',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.unchangedSearchInLoop,
    label: 'the check for graph searches that a loop repeats',
    unchecked: 'Searches of a graph or tree that a loop repeats',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.overwrittenOptionalSpread,
    label: 'the check for optional values that replace each other',
    unchecked: 'Optional values that replace each other',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.overwrittenMerge,
    label: 'the check for merged values that a spread replaces',
    unchecked: 'Merged values that a spread replaces',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.importedStateChange,
    label: 'the check for changes to what another module exports',
    unchecked: "Changes to other modules' objects",
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.skippedRequestValidation,
    label: 'the check for validation rules that never run',
    unchecked: 'Validation rules on request classes that never run',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.unroundedCents,
    label: 'the check for prices turned into cents without rounding',
    unchecked: 'Prices turned into cents without rounding',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.ignoredFalsyValue,
    label: 'the check for given values that are ignored as missing',
    unchecked: 'Given values that are ignored as missing',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.paymentAmountFromRequest,
    label: 'the check for payments whose amount the buyer sets',
    unchecked: 'Payment amounts that come from the request',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.requestWithoutRoute,
    label: 'the check for requests that no route answers',
    unchecked: 'Requests to a route that does not exist or refuses the method',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.skippedMonth,
    label: 'the check for months added to a day that the next month does not have',
    unchecked: 'Months added to a day that the next month does not have',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.lostStoredUpdate,
    label: 'the check for stored numbers that two requests overwrite',
    unchecked: 'Stored numbers that are read, changed and written back',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.storedSecretInResponse,
    label: 'the check for stored secrets that are sent to the client',
    unchecked: 'Password hashes and other stored secrets that are sent to the client',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.rowChangeWithoutEffect,
    label: 'the check for changes to stored rows that have no effect',
    unchecked: 'Changes to Mongoose documents and Sequelize instances that are dropped',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.hiddenJobFailure,
    label: 'the check for queue consumers that hide their failure',
    unchecked: 'Queue consumers that hide their failure',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.unverifiedTokenTrusted,
    label: 'the check for tokens that are trusted without their signature',
    unchecked: 'Tokens that are decoded, never verified, and then trusted',
    reads: SCRIPTS,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.queryOutsideTransaction,
    label: 'the check for queries that leave their transaction',
    unchecked: 'Queries inside a transaction that run on the outer client',
    reads: SCRIPTS,
  },
];

export function scriptCheckFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  return CHECKS.flatMap(({ reads, ...check }) => {
    const files = request.files.filter((file) => reads.test(file));
    return singleRuleFindings({ ...request, files }, check, hooks);
  });
}
