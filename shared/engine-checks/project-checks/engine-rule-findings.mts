import { exceptionMatcher } from '../../rules/exceptions.mts';
import { type FindingAnchor, hash, ruleFindingFactory } from '../../rules/finding-parts.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../values/readers.mts';
import { findEngine } from '../../engine/engine-binary.mts';
import type { EngineEnvironment, EngineHooks } from '../../engine/engine-run.mts';
import { engineAnswer } from '../../engine/model/engine-facts.mts';
import { NO_ENGINE_REASON } from '../../engine/notices/engine-notices.mts';
import {
  noteEngineFailure,
  noteFailedEngine,
  noteMissingEngine,
} from '../../engine/notices/notice-scope.mts';

export type ProjectCheckRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly environment: EngineEnvironment;
  readonly analyzerName: string;
  readonly exceptions: readonly unknown[] | undefined;
};

type ProjectCheckStep = {
  readonly step: string;
  readonly tool: string;
  readonly label: string;
  readonly unchecked: string;
};

export type ProjectCheckRun = {
  readonly step: ProjectCheckStep;
  readonly command: readonly string[];
  readonly files: readonly string[];
};

export type ProjectCheckRules = {
  readonly ids: readonly string[];
  readonly failing?: readonly string[];
  readonly subjectOf: (row: unknown) => string;
  readonly anchorOf?: (rule: string, subject: string) => FindingAnchor | undefined;
};

type SingleRuleCheck = {
  readonly rule: string;
  readonly label: string;
  readonly unchecked: string;
  readonly subjectOf?: (row: unknown) => string;
};

function messageOf(row: unknown): string {
  return textOf(fieldOf(row, 'message'));
}

function engineRows(
  { projectRoot, environment }: ProjectCheckRequest,
  { step, command, files }: ProjectCheckRun,
  hooks: EngineHooks,
): readonly unknown[] {
  const request = { projectRoot, files, environment };
  const { value: output, ended } = engineAnswer(command, request, hooks);
  if (output === undefined) {
    noteFailedEngine(step, command.join(' '), ended);
    return [];
  }
  const unread = listOf(fieldOf(output, 'handBacks')).map((entry) =>
    textOf(fieldOf(entry, 'file')),
  );
  if (unread.length > 0) {
    noteEngineFailure(step, `the engine could not read ${unread.join(', ')}`);
  }
  return listOf(fieldOf(output, 'findings'));
}

export function rowFindings(
  { analyzerName, exceptions }: Pick<ProjectCheckRequest, 'analyzerName' | 'exceptions'>,
  { ids, failing = [], subjectOf, anchorOf }: ProjectCheckRules,
  rows: readonly unknown[],
): Finding[] {
  const finding = ruleFindingFactory(
    { analyzerName, isExcepted: exceptionMatcher(exceptions) },
    (rule) => !failing.includes(rule),
  );
  return rows.flatMap((row) => {
    const rule = textOf(fieldOf(row, 'rule'));
    if (!ids.includes(rule)) {
      return [];
    }
    const subject = subjectOf(row);
    return finding({
      rule,
      path: textOf(fieldOf(row, 'file')),
      identity: `${rule}:${hash(subject)}`,
      line: numberOr(fieldOf(row, 'line'), 1),
      anchor: anchorOf?.(rule, subject),
      message: messageOf(row),
    });
  });
}

export function engineRuleFindings(
  request: ProjectCheckRequest,
  check: ProjectCheckRules & { readonly runs: readonly ProjectCheckRun[] },
  hooks: EngineHooks,
): Finding[] {
  if (request.files.length === 0) {
    return [];
  }
  if (findEngine(request.environment) === undefined) {
    for (const { step } of check.runs) {
      noteMissingEngine(step, NO_ENGINE_REASON);
    }
    return [];
  }
  const rows = check.runs.flatMap((run) => engineRows(request, run, hooks));
  return rowFindings(request, check, rows);
}

export function singleRuleFindings(
  request: ProjectCheckRequest,
  { rule, label, unchecked, subjectOf = messageOf }: SingleRuleCheck,
  hooks: EngineHooks,
): Finding[] {
  const step = { step: rule, tool: 'structure', label, unchecked };
  const runs = [{ step, command: [rule], files: request.files }];
  return engineRuleFindings(request, { ids: [rule], subjectOf, runs }, hooks);
}
