import {
  FAILING_STATED_RULES,
  STATED_RULE_IDS,
} from '../../project-rules/families/stated-rules.mts';
import type { FindingAnchor } from '../../rules/finding-parts.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, textOf } from '../../values/readers.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import {
  projectCheckFindings,
  rowFindings,
  rulesCheck,
  type ProjectCheck,
  type ProjectCheckRequest,
  type ProjectCheckRun,
} from '../project-checks/engine-rule-findings.mts';

const TOOL = 'structure';

const STEP = {
  step: 'stated-values',
  tool: TOOL,
  label:
    'the check for restated formats, lists and schemas, libraries, hook logic, repeated blocks, defaults and unread settings',
  unchecked:
    'Regexes, lists and schema types written twice, second libraries, copies of library functions, repeated hook logic, repeated blocks, conflicting defaults and unread settings',
};

const COPY_STEP = {
  step: 'helper-copies',
  tool: TOOL,
  label: 'the check for helpers written again',
  unchecked: 'Small functions written again under another name',
};

const HELPER_LANGUAGES = [['typescript', /\.[cm]?[jt]sx?$/u]] as const;

const REPEAT_STEP = {
  step: 'java-repeats',
  tool: TOOL,
  label: 'the check for conditions and conversions written again',
  unchecked: 'One condition on a Java type, or one conversion between two types, written again',
};

export type StatedValuesRequest = ProjectCheckRequest;

function copyRuns(files: readonly string[]): ProjectCheckRun[] {
  return HELPER_LANGUAGES.flatMap(([language, pattern]) => {
    const written = files.filter((file) => pattern.test(file));
    if (written.length === 0) {
      return [];
    }
    const rule = STATED_RULE_IDS.helperCopy;
    const command = ['helpers', '--language', language, '--findings', '--rules', rule];
    return [{ step: COPY_STEP, command, files: written }];
  });
}

function repeatRuns(files: readonly string[]): ProjectCheckRun[] {
  const written = files.filter((file) => file.endsWith('.java'));
  if (written.length === 0) {
    return [];
  }
  return [{ step: REPEAT_STEP, command: ['java-repeats', '--lombok'], files: written }];
}

function subjectOf(row: unknown): string {
  return textOf(fieldOf(fieldOf(row, 'data'), 'subject'));
}

function anchorOf(rule: string, subject: string): FindingAnchor | undefined {
  if (rule !== STATED_RULE_IDS.repeatedCondition) {
    return undefined;
  }
  const [type = '', decision = ''] = subject.split(' ');
  const parts = decision.split('|');
  const withOneUnnamed = parts.map((unnamed, left) => {
    const shape = unnamed.replaceAll(/[\p{L}\p{N}_$]+/gu, '_');
    return [type, ...parts.filter((_, at) => at !== left), shape].join(' ');
  });
  return { key: decision, otherKeys: withOneUnnamed, moveKey: subject };
}

export function repeatFindings(
  request: Pick<StatedValuesRequest, 'analyzerName' | 'exceptions'>,
  rows: readonly unknown[],
): Finding[] {
  const ids = [STATED_RULE_IDS.repeatedCondition];
  return rowFindings(request, { ids, failing: FAILING_STATED_RULES, subjectOf, anchorOf }, rows);
}

/** The check for what the files state more than once. */
export function statedValueCheck(request: StatedValuesRequest): ProjectCheck {
  const stated = { step: STEP, command: ['stated-values'], files: request.files };
  const runs = [stated, ...copyRuns(request.files), ...repeatRuns(request.files)];
  const ids = Object.values(STATED_RULE_IDS);
  return rulesCheck(request, { ids, failing: FAILING_STATED_RULES, subjectOf, anchorOf, runs });
}

export function statedValueFindings(
  request: StatedValuesRequest,
  hooks: EngineHooks = {},
): Finding[] {
  return projectCheckFindings(request.environment, [statedValueCheck(request)], hooks).flat();
}
