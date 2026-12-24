import { STATED_RULE_IDS } from '../../project-rules/families/stated-rules.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, textOf } from '../../values/readers.mts';
import type { EngineHooks } from '../engine-run.mts';
import {
  engineRuleFindings,
  type ProjectCheckRequest,
  type ProjectCheckRun,
} from '../project-checks/engine-rule-findings.mts';

const STEP = {
  step: 'stated-values',
  tool: 'structure',
  label: 'the check for repeated formats, restated lists and schemas and second libraries',
  unchecked:
    'Regexes written in several files, lists and schema types written out twice and second libraries',
};

const COPY_STEP = {
  step: 'helper-copies',
  tool: 'structure',
  label: 'the check for helpers written again',
  unchecked: 'Small functions written again under another name',
};

const HELPER_LANGUAGES = [['typescript', /\.[cm]?[jt]sx?$/u]] as const;

const CONDITION_STEP = {
  step: 'java-conditions',
  tool: 'structure',
  label: 'the check for business conditions written in several files',
  unchecked: 'One condition on a Java type written again in another file',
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

function conditionRuns(files: readonly string[]): ProjectCheckRun[] {
  const written = files.filter((file) => file.endsWith('.java'));
  if (written.length === 0) {
    return [];
  }
  return [{ step: CONDITION_STEP, command: ['java-conditions', '--lombok'], files: written }];
}

function subjectOf(row: unknown): string {
  return textOf(fieldOf(fieldOf(row, 'data'), 'subject'));
}

export function statedValueFindings(
  request: StatedValuesRequest,
  hooks: EngineHooks = {},
): Finding[] {
  const stated = { step: STEP, command: ['stated-values'], files: request.files };
  const runs = [stated, ...copyRuns(request.files), ...conditionRuns(request.files)];
  const ids = Object.values(STATED_RULE_IDS);
  return engineRuleFindings(request, { ids, subjectOf, runs }, hooks);
}
