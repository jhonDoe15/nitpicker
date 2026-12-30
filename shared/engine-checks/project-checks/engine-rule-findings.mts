import { engineCrashedOn } from '../../engine/notices/crashes/crash-log.mts';
import { acceptedBy } from '../../project-rules/families/rule-choices.mts';
import { exceptionMatcher } from '../../rules/exceptions.mts';
import { type FindingAnchor, hash, ruleFindingFactory } from '../../rules/finding-parts.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, listOf, numberOr, optionalText, textOf } from '../../values/readers.mts';
import { findEngine } from '../../engine/engine-binary.mts';
import type { EngineEnvironment, EngineHooks, EngineRun } from '../../engine/engine-run.mts';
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
  readonly rules?: unknown;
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
  readonly isPlace?: (row: unknown) => boolean;
  readonly anchorOf?: (rule: string, subject: string) => FindingAnchor | undefined;
};

export type SingleRuleCheck = {
  readonly rule: string;
  readonly label: string;
  readonly unchecked: string;
};

function messageOf(row: unknown): string {
  return textOf(fieldOf(row, 'message'));
}

function placeOf(row: unknown): string | undefined {
  return optionalText(fieldOf(fieldOf(row, 'data'), 'subject'));
}

function placeOrMessageOf(row: unknown): string {
  return placeOf(row) ?? messageOf(row);
}

function placeCounter(): (key: string, line: number) => number {
  const lines = new Map<string, number[]>();
  return (key, line) => {
    const seen = lines.get(key) ?? [];
    if (!seen.includes(line)) {
      seen.push(line);
      lines.set(key, seen);
    }
    return seen.indexOf(line) + 1;
  };
}

type Answered = { readonly output: unknown; readonly command: string; readonly ended: EngineRun };

function answeredRows(
  step: ProjectCheckStep,
  { output, command, ended }: Answered,
): readonly unknown[] {
  if (output === undefined) {
    noteFailedEngine(step, command, ended);
    return [];
  }
  const unread = listOf(fieldOf(output, 'handBacks'))
    .map((entry) => textOf(fieldOf(entry, 'file')))
    .filter((file) => !engineCrashedOn(file));
  if (unread.length > 0) {
    noteEngineFailure(step, `the engine could not read ${unread.join(', ')}`);
  }
  return listOf(fieldOf(output, 'findings'));
}

function engineRows(
  { projectRoot, environment }: ProjectCheckRequest,
  { step, command, files }: ProjectCheckRun,
  hooks: EngineHooks,
): readonly unknown[] {
  const { value, ended } = engineAnswer(command, { projectRoot, files, environment }, hooks);
  return answeredRows(step, { output: value, command: command.join(' '), ended });
}

export function rowFindings(
  { analyzerName, exceptions }: Pick<ProjectCheckRequest, 'analyzerName' | 'exceptions'>,
  { ids, failing = [], subjectOf, isPlace, anchorOf }: ProjectCheckRules,
  rows: readonly unknown[],
): Finding[] {
  const finding = ruleFindingFactory(
    { analyzerName, isExcepted: exceptionMatcher(exceptions) },
    (rule) => !failing.includes(rule),
  );
  const atPlace = placeCounter();
  return rows.flatMap((row) => {
    const rule = textOf(fieldOf(row, 'rule'));
    if (!ids.includes(rule)) {
      return [];
    }
    const subject = subjectOf(row);
    const path = textOf(fieldOf(row, 'file'));
    const identity = `${rule}:${hash(subject)}`;
    const line = numberOr(fieldOf(row, 'line'), 1);
    const occurrence =
      isPlace?.(row) === true ? atPlace(`${rule}\0${path}\0${identity}`, line) : undefined;
    const anchor = anchorOf?.(rule, subject);
    return finding({ rule, path, identity, line, anchor, message: messageOf(row), occurrence });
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

function stepOf({ rule, label, unchecked }: SingleRuleCheck): ProjectCheckStep {
  return { step: rule, tool: 'structure', label, unchecked };
}

function singleRules(rule: string): ProjectCheckRules {
  return {
    ids: [rule],
    subjectOf: placeOrMessageOf,
    isPlace: (row: unknown) => placeOf(row) !== undefined,
  };
}

export function singleRuleFindings(
  request: ProjectCheckRequest,
  check: SingleRuleCheck,
  hooks: EngineHooks,
): Finding[] {
  const { rule } = check;
  const accepted = acceptedBy(request.rules, rule);
  const command = accepted.length === 0 ? [rule] : [rule, '--accept', accepted.join(',')];
  const runs = [{ step: stepOf(check), command, files: request.files }];
  return engineRuleFindings(request, { ...singleRules(rule), runs }, hooks);
}

const SCRIPT_CHECKS = 'script-checks';

export function sharedRunFindings(
  request: ProjectCheckRequest,
  checks: readonly SingleRuleCheck[],
  hooks: EngineHooks,
): Map<string, Finding[]> {
  if (checks.length === 0) {
    return new Map();
  }
  if (findEngine(request.environment) === undefined) {
    for (const check of checks) {
      noteMissingEngine(stepOf(check), NO_ENGINE_REASON);
    }
    return new Map();
  }
  const command = [SCRIPT_CHECKS, '--rules', checks.map(({ rule }) => rule).join(',')];
  const { value, ended } = engineAnswer(command, request, hooks);
  const answers = fieldOf(value, 'checks');
  return new Map(
    checks.map((check) => {
      const answered = { output: fieldOf(answers, check.rule), command: SCRIPT_CHECKS, ended };
      const rows = answeredRows(stepOf(check), answered);
      return [check.rule, rowFindings(request, singleRules(check.rule), rows)];
    }),
  );
}
