import { PROJECT_CHECK_RULE_IDS } from '../../project-rules/families/project-check-rules.mts';
import { TYPESCRIPT_FILE } from '../../patterns/file-patterns.mts';
import type { Finding } from '../../values/findings.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import { acceptedBy } from '../../project-rules/families/rule-choices.mts';
import {
  sharedRunFindings,
  singleRuleFindings,
  type ProjectCheckRequest,
  type SingleRuleCheck,
} from './engine-rule-findings.mts';

const SCRIPTS = /./u;
const RENDERING = /\.[jt]sx$/u;

type ScriptCheck = SingleRuleCheck & {
  readonly reads: RegExp;
  readonly readsOneFile?: true;
};

const CHECKS: readonly ScriptCheck[] = [
  {
    rule: PROJECT_CHECK_RULE_IDS.listItemFetch,
    label: 'the check for list rows that fetch their own data',
    unchecked: 'List rows that send a request each',
    reads: RENDERING,
    readsOneFile: true,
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
    readsOneFile: true,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.lossyJsonType,
    label: 'the check for types that JSON cannot hold',
    unchecked: 'Dates, maps and sets in the types of JSON values',
    reads: TYPESCRIPT_FILE,
    readsOneFile: true,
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
    readsOneFile: true,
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
    readsOneFile: true,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.overwrittenOptionalSpread,
    label: 'the check for optional values that replace each other',
    unchecked: 'Optional values that replace each other',
    reads: SCRIPTS,
    readsOneFile: true,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.overwrittenMerge,
    label: 'the check for merged values that a spread replaces',
    unchecked: 'Merged values that a spread replaces',
    reads: SCRIPTS,
    readsOneFile: true,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.importedStateChange,
    label: 'the check for changes to what another module exports',
    unchecked: "Changes to other modules' objects",
    reads: SCRIPTS,
    readsOneFile: true,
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
    readsOneFile: true,
  },
  {
    rule: PROJECT_CHECK_RULE_IDS.ignoredFalsyValue,
    label: 'the check for given values that are ignored as missing',
    unchecked: 'Given values that are ignored as missing',
    reads: SCRIPTS,
    readsOneFile: true,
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
];

export function scriptCheckFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  const asked = CHECKS.filter(({ reads }) => request.files.some((file) => reads.test(file)));
  const together = asked.filter(
    ({ rule, readsOneFile }) =>
      readsOneFile === true && acceptedBy(request.rules, rule).length === 0,
  );
  const shared = sharedRunFindings(request, together, hooks);
  const isShared = new Set<string>(together.map(({ rule }) => rule));
  return asked.flatMap(({ reads, ...check }) =>
    isShared.has(check.rule)
      ? (shared.get(check.rule) ?? [])
      : singleRuleFindings(
          { ...request, files: request.files.filter((file) => reads.test(file)) },
          check,
          hooks,
        ),
  );
}
