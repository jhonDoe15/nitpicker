import { exceptionMatcher } from '../../rules/exceptions.mts';
import { hash, ruleFindingFactory } from '../../rules/finding-parts.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../values/readers.mts';
import { findEngine } from '../engine-binary.mts';
import type { EngineEnvironment, EngineHooks } from '../engine-run.mts';
import { engineFacts } from '../model/engine-facts.mts';
import { NO_ENGINE_REASON } from '../notices/engine-notices.mts';
import { noteEngineFailure, noteMissingEngine } from '../notices/notice-scope.mts';

export type ProjectCheckRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly environment: EngineEnvironment;
  readonly analyzerName: string;
  readonly exceptions: readonly unknown[] | undefined;
};

export type ProjectCheck = {
  readonly command: string;
  readonly ids: readonly string[];
  readonly label: string;
  readonly unchecked: string;
  readonly subjectOf: (row: unknown) => string;
};

function reportedRows(
  check: ProjectCheck,
  { projectRoot, files, environment }: ProjectCheckRequest,
  hooks: EngineHooks,
): readonly unknown[] {
  const { command, label, unchecked } = check;
  const step = { step: command, tool: 'structure', label, unchecked };
  if (findEngine(environment) === undefined) {
    noteMissingEngine(step, NO_ENGINE_REASON);
    return [];
  }
  const output = engineFacts([command], { projectRoot, files, environment }, hooks);
  if (output === undefined) {
    noteEngineFailure(step, `the engine failed: ${command} did not finish`);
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

export function engineRuleFindings(
  check: ProjectCheck,
  request: ProjectCheckRequest,
  hooks: EngineHooks,
): Finding[] {
  if (request.files.length === 0) {
    return [];
  }
  const finding = ruleFindingFactory(
    { analyzerName: request.analyzerName, isExcepted: exceptionMatcher(request.exceptions) },
    (rule) => check.ids.includes(rule),
  );
  return reportedRows(check, request, hooks).flatMap((row) => {
    const rule = textOf(fieldOf(row, 'rule'));
    if (!check.ids.includes(rule)) {
      return [];
    }
    return finding({
      rule,
      path: textOf(fieldOf(row, 'file')),
      identity: `${rule}:${hash(check.subjectOf(row))}`,
      line: numberOr(fieldOf(row, 'line'), 1),
      message: textOf(fieldOf(row, 'message')),
    });
  });
}
