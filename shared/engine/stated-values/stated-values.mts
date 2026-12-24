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

const COPY_STEP = {
  step: 'helper-copies',
  tool: 'structure',
  label: 'the check for helpers written again',
  unchecked: 'Small functions written again under another name',
};

const HELPER_LANGUAGES = [
  ['typescript', /\.[cm]?[jt]sx?$/u],
  ['java', /\.java$/u],
  ['rust', /\.rs$/u],
] as const;

export type StatedValuesRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly environment: EngineEnvironment;
  readonly analyzerName: string;
  readonly exceptions: readonly unknown[] | undefined;
};

type Run = {
  readonly step: typeof STEP;
  readonly command: readonly string[];
  readonly files: readonly string[];
};

function engineRows(
  { projectRoot, environment }: StatedValuesRequest,
  { step, command, files }: Run,
  hooks: EngineHooks,
): readonly unknown[] {
  const output = engineFacts(command, { projectRoot, files, environment }, hooks);
  if (output === undefined) {
    noteEngineFailure(step, `the engine failed: ${command[0]} did not finish`);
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

function copyRuns(files: readonly string[]): Run[] {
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

function reportedRows(request: StatedValuesRequest, hooks: EngineHooks): readonly unknown[] {
  if (findEngine(request.environment) === undefined) {
    noteMissingEngine(STEP, NO_ENGINE_REASON);
    noteMissingEngine(COPY_STEP, NO_ENGINE_REASON);
    return [];
  }
  const stated = { step: STEP, command: ['stated-values'], files: request.files };
  return [stated, ...copyRuns(request.files)].flatMap((run) => engineRows(request, run, hooks));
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
