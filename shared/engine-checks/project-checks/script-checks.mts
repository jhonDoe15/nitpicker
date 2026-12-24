import { PROJECT_CHECK_RULE_IDS } from '../../project-rules/families/project-check-rules.mts';
import { TYPESCRIPT_FILE } from '../../patterns/file-patterns.mts';
import type { Finding } from '../../values/findings.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import {
  engineRuleFindings,
  messageOf,
  type ProjectCheckRequest,
} from './engine-rule-findings.mts';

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
];

function checkFindings(
  request: ProjectCheckRequest,
  { rule, label, unchecked, reads }: (typeof CHECKS)[number],
  hooks: EngineHooks,
): Finding[] {
  const files = request.files.filter((file) => reads.test(file));
  const step = { step: rule, tool: 'structure', label, unchecked };
  const runs = [{ step, command: [rule], files }];
  return engineRuleFindings(
    { ...request, files },
    { ids: [rule], subjectOf: messageOf, runs },
    hooks,
  );
}

export function scriptCheckFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  return CHECKS.flatMap((check) => checkFindings(request, check, hooks));
}
