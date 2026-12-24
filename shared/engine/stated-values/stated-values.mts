import { STATED_RULE_IDS } from '../../project-rules/families/stated-rules.mts';
import { exceptionMatcher } from '../../rules/exceptions.mts';
import { hash, ruleFindingFactory } from '../../rules/finding-parts.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../values/readers.mts';
import { findEngine } from '../engine-binary.mts';
import type { EngineEnvironment, EngineHooks } from '../engine-run.mts';
import { engineFacts } from '../model/engine-facts.mts';
import { NO_ENGINE_REASON } from '../notices/engine-notices.mts';
import { noteEngineFailure, noteMissingEngine } from '../notices/notice-scope.mts';

const STEP = {
  step: 'stated-values',
  tool: 'structure',
  label: 'the check for repeated formats, restated lists and second libraries',
  unchecked: 'Regexes written in several files, lists written out twice and second libraries',
};

export type StatedValuesRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly environment: EngineEnvironment;
  readonly analyzerName: string;
  readonly exceptions: readonly unknown[] | undefined;
};

function reportedRows(
  { projectRoot, files, environment }: StatedValuesRequest,
  hooks: EngineHooks,
): readonly unknown[] {
  if (findEngine(environment) === undefined) {
    noteMissingEngine(STEP, NO_ENGINE_REASON);
    return [];
  }
  const output = engineFacts(['stated-values'], { projectRoot, files, environment }, hooks);
  if (output === undefined) {
    noteEngineFailure(STEP, 'the engine failed: stated-values did not finish');
    return [];
  }
  const unread = listOf(fieldOf(output, 'handBacks')).map((entry) =>
    textOf(fieldOf(entry, 'file')),
  );
  if (unread.length > 0) {
    noteEngineFailure(STEP, `the engine could not read ${unread.join(', ')}`);
  }
  return listOf(fieldOf(output, 'findings'));
}

export function statedValueFindings(
  request: StatedValuesRequest,
  hooks: EngineHooks = {},
): Finding[] {
  if (request.files.length === 0) {
    return [];
  }
  const ids = Object.values(STATED_RULE_IDS);
  const finding = ruleFindingFactory(
    { analyzerName: request.analyzerName, isExcepted: exceptionMatcher(request.exceptions) },
    (rule) => ids.includes(rule),
  );
  return reportedRows(request, hooks).flatMap((row) => {
    const rule = textOf(fieldOf(row, 'rule'));
    if (!ids.includes(rule)) {
      return [];
    }
    const subject = textOf(fieldOf(fieldOf(row, 'data'), 'subject'));
    return finding({
      rule,
      path: textOf(fieldOf(row, 'file')),
      identity: `${rule}:${hash(subject)}`,
      line: numberOr(fieldOf(row, 'line'), 1),
      message: textOf(fieldOf(row, 'message')),
    });
  });
}
