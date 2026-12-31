import { engineCrashedOn } from '../../engine/notices/crashes/crash-log.mts';
import { acceptedBy } from '../../project-rules/families/rule-choices.mts';
import { exceptionMatcher } from '../../rules/exceptions.mts';
import { type FindingAnchor, hash, ruleFindingFactory } from '../../rules/finding-parts.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, listOf, numberOr, optionalText, textOf } from '../../values/readers.mts';
import { type EngineEnvironment, type EngineHooks, NOT_FOUND } from '../../engine/engine-run.mts';
import {
  engineAnswers,
  filesQuestion,
  type EngineQuestion,
} from '../../engine/model/engine-answers.mts';
import type { EngineAnswer } from '../../engine/model/engine-facts.mts';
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

/** A check that asks the engine and reads its answers, which come in the order of the questions. */
export type ProjectCheck<Row = Finding> = {
  readonly questions: readonly EngineQuestion[];
  readonly findings: (answers: readonly EngineAnswer[]) => readonly Row[];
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

type Answered = EngineAnswer & { readonly command: string };

function answeredRows(
  step: ProjectCheckStep,
  { value, command, ended }: Answered,
): readonly unknown[] {
  if (ended === NOT_FOUND) {
    noteMissingEngine(step, NO_ENGINE_REASON);
    return [];
  }
  if (value === undefined) {
    noteFailedEngine(step, command, ended);
    return [];
  }
  const unread = listOf(fieldOf(value, 'handBacks'))
    .map((entry) => textOf(fieldOf(entry, 'file')))
    .filter((file) => !engineCrashedOn(file));
  if (unread.length > 0) {
    noteEngineFailure(step, `the engine could not read ${unread.join(', ')}`);
  }
  return listOf(fieldOf(value, 'findings'));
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

/** The check whose findings are the rows of these runs, which leave out those without files. */
export function rulesCheck(
  request: ProjectCheckRequest,
  { runs: all, ...rules }: ProjectCheckRules & { readonly runs: readonly ProjectCheckRun[] },
): ProjectCheck {
  const { projectRoot } = request;
  const runs = all.filter(({ files }) => files.length > 0);
  return {
    questions: runs.map(({ command, files }) => filesQuestion(command, { projectRoot, files })),
    findings: (answers) => {
      const rows = runs.flatMap(({ step, command }, at) => {
        const { value, ended = NOT_FOUND } = answers[at] ?? {};
        return answeredRows(step, { value, ended, command: command.join(' ') });
      });
      return rowFindings(request, rules, rows);
    },
  };
}

/** The findings of each check, from one run of the engine. */
export function projectCheckFindings<Row = Finding>(
  environment: EngineEnvironment,
  checks: readonly ProjectCheck<Row>[],
  hooks: EngineHooks = {},
): readonly (readonly Row[])[] {
  const questions = checks.flatMap((check) => check.questions);
  const answers = engineAnswers(questions, environment, hooks);
  let from = 0;
  return checks.map((check) => {
    const own = answers.slice(from, from + check.questions.length);
    from += own.length;
    return check.findings(own);
  });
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

export function singleRuleCheck(
  request: ProjectCheckRequest,
  check: SingleRuleCheck,
): ProjectCheck {
  const { rule } = check;
  const accepted = acceptedBy(request.rules, rule);
  const command = accepted.length === 0 ? [rule] : [rule, '--accept', accepted.join(',')];
  const runs = [{ step: stepOf(check), command, files: request.files }];
  return rulesCheck(request, { ...singleRules(rule), runs });
}
