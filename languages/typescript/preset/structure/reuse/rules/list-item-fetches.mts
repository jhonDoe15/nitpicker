import { LIST_FETCH_RULE_IDS } from '../../../../../../shared/project-rules/families/list-fetch-rules.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import type { EngineHooks } from '../../../../../../shared/engine/engine-run.mts';
import { engineFacts } from '../../../../../../shared/engine/model/engine-facts.mts';
import { NO_ENGINE_REASON } from '../../../../../../shared/engine/notices/engine-notices.mts';
import {
  noteEngineFailure,
  noteMissingEngine,
} from '../../../../../../shared/engine/notices/notice-scope.mts';
import type { StatedValuesRequest } from '../../../../../../shared/engine/stated-values/stated-values.mts';
import { exceptionMatcher } from '../../../../../../shared/rules/exceptions.mts';
import { hash, ruleFindingFactory } from '../../../../../../shared/rules/finding-parts.mts';
import type { Finding } from '../../../../../../shared/values/findings.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../../../../shared/values/readers.mts';

const STEP = {
  step: 'list-item-fetch',
  tool: 'structure',
  label: 'the check for list rows that fetch their own data',
  unchecked: 'List rows that send a request each',
};

const RENDERING = /\.[jt]sx$/u;

function reportedRows(
  { projectRoot, files, environment }: StatedValuesRequest,
  hooks: EngineHooks,
): readonly unknown[] {
  if (findEngine(environment) === undefined) {
    noteMissingEngine(STEP, NO_ENGINE_REASON);
    return [];
  }
  const output = engineFacts(['list-item-fetch'], { projectRoot, files, environment }, hooks);
  if (output === undefined) {
    noteEngineFailure(STEP, 'the engine failed: list-item-fetch did not finish');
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

export function listItemFetchFindings(
  request: StatedValuesRequest,
  hooks: EngineHooks = {},
): Finding[] {
  const files = request.files.filter((file) => RENDERING.test(file));
  if (files.length === 0) {
    return [];
  }
  const rule = LIST_FETCH_RULE_IDS.listItemFetch;
  const finding = ruleFindingFactory(
    { analyzerName: request.analyzerName, isExcepted: exceptionMatcher(request.exceptions) },
    (name) => name === rule,
  );
  return reportedRows({ ...request, files }, hooks).flatMap((row) => {
    const message = textOf(fieldOf(row, 'message'));
    return finding({
      rule,
      path: textOf(fieldOf(row, 'file')),
      identity: `${rule}:${hash(message)}`,
      line: numberOr(fieldOf(row, 'line'), 1),
      message,
    });
  });
}
