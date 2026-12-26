import { readFileSync } from 'node:fs';
import path from 'node:path';
import type { Rule } from 'eslint';
import { engineFindingsFile } from '../../../../../shared/engine/engine-findings-file.mts';
import { cachedValue } from '../../../../../shared/values/caching/cached-value.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { FINDING_KIND, handBackKey, isSetKind, type SetKind } from './replay-file.mts';
import { type Offered, offeredOf, offerOf } from './replay-fixes.mts';
import { PLAIN_REPLAY, withReplayDecoration } from './decorations/replay-decoration.mts';

type Place = { readonly line: number; readonly column: number };
type Conditions = readonly (readonly [string, string])[];
type Holds = (conditions: Conditions, filename: string) => boolean;

type Report = {
  readonly message: string;
  readonly start: Place;
  readonly end: Place | undefined;
  readonly conditions: Conditions;
  readonly offered: Offered;
};
type Replay = {
  readonly own: ReadonlySet<string>;
  readonly covered: ReadonlySet<string>;
  readonly rules: ReadonlySet<string>;
  readonly typedCovered: ReadonlySet<string>;
  readonly typedRules: ReadonlySet<string>;
  readonly handedBack: ReadonlySet<string>;
  readonly reports: ReadonlyMap<string, readonly Report[]>;
};

const NONE: Replay = {
  own: new Set(),
  covered: new Set(),
  rules: new Set(),
  typedCovered: new Set(),
  typedRules: new Set(),
  handedBack: new Set(),
  reports: new Map(),
};
const replays = new Map<string, Replay>();
function reportKey(file: string, ruleId: string): string {
  return JSON.stringify([file, ruleId]);
}

function placeOf(line: unknown, column: unknown): Place | undefined {
  return typeof line === 'number' && typeof column === 'number'
    ? { line, column: column - 1 }
    : undefined;
}

function reportFrom(row: unknown): { readonly key: string; readonly report: Report } | undefined {
  const [name, ruleId, line, column, message, endLine, endColumn, conditions, fix, suggest] =
    listOf(row);

  const start = placeOf(line, column);
  if (start === undefined) {
    return undefined;
  }
  const report = {
    message: String(message),
    start,
    end: placeOf(endLine, endColumn),
    conditions: listOf(conditions).map((pair) => {
      const [kind, value] = listOf(pair).map(String);
      return [kind ?? '', value ?? ''] as const;
    }),
    offered: offeredOf(fix, suggest),
  };
  return { key: reportKey(String(name), String(ruleId)), report };
}

function readReplay(file: string): Replay {
  const sets: Record<SetKind, Set<string>> = {
    file: new Set(),
    ownFile: new Set(),
    rule: new Set(),
    typedFile: new Set(),
    typedRule: new Set(),
    handBack: new Set(),
  };
  const reports = new Map<string, Report[]>();
  for (const line of readFileSync(file, 'utf8').split(/\r\n|\r|\n/u)) {
    const [kind, value] = line === '' ? [] : listOf(parseJson(line));
    if (isSetKind(kind)) {
      sets[kind].add(String(value));
    }
    const found = kind === FINDING_KIND ? reportFrom(value) : undefined;
    if (found !== undefined) {
      const group = reports.get(found.key) ?? [];
      group.push(found.report);
      reports.set(found.key, group);
    }
  }
  return {
    own: sets.ownFile,
    covered: sets.file,
    rules: sets.rule,
    typedCovered: sets.typedFile,
    typedRules: sets.typedRule,
    handedBack: sets.handBack,
    reports,
  };
}

function replayOf(): Replay {
  const file = engineFindingsFile();
  return file === undefined || file === '' ? NONE : cachedValue(replays, file, readReplay);
}

function projectFile(context: Pick<Rule.RuleContext, 'cwd' | 'filename'>): string {
  return path.relative(context.cwd, context.filename).replaceAll('\\', '/');
}

export function engineCovers(
  ruleId: string,
  context: Pick<Rule.RuleContext, 'cwd' | 'filename'>,
): boolean {
  const replay = replayOf();
  const covered = replay.typedRules.has(ruleId) ? replay.typedCovered : replay.covered;
  const file = projectFile(context);
  return (
    replay.rules.has(ruleId) &&
    covered.has(file) &&
    !replay.handedBack.has(handBackKey(file, ruleId))
  );
}

function needsMissingProgram(
  ruleId: string,
  rule: Rule.RuleModule,
  context: Rule.RuleContext,
): boolean {
  if (!replayOf().typedRules.has(ruleId)) {
    return false;
  }
  const docs = rule.meta?.docs;
  const program = fieldOf(context.sourceCode.parserServices, 'program');
  return (
    fieldOf(docs, 'requiresTypeChecking') === true && (program === undefined || program === null)
  );
}

function locationOf({
  start,
  end,
}: Report): Place | { readonly start: Place; readonly end: Place } {
  return end === undefined ? start : { start, end };
}

function withoutConditions(conditions: Conditions): boolean {
  return conditions.length === 0;
}

function replayedReports(
  ruleId: string,
  context: Rule.RuleContext,
  holds: Holds,
): Rule.RuleListener {
  const reports = replayOf().reports.get(reportKey(projectFile(context), ruleId)) ?? [];
  return {
    Program() {
      for (const report of reports.filter((found) => holds(found.conditions, context.filename))) {
        context.report({
          message: report.message,
          loc: locationOf(report),
          ...offerOf(report.offered),
        });
      }
    },
  };
}

/** A rule of another plugin that reports the engine's findings, and runs itself on a file the engine left to it. */
export function replayedByEngine(
  ruleId: string,
  rule: Rule.RuleModule,
  holds: Holds = withoutConditions,
): Rule.RuleModule {
  const replayed: Rule.RuleModule = {
    ...rule,
    create(context) {
      if (engineCovers(ruleId, context)) {
        return replayedReports(ruleId, context, holds);
      }
      return needsMissingProgram(ruleId, rule, context) ? {} : rule.create(context);
    },
  };
  return holds === withoutConditions
    ? withReplayDecoration(replayed, () => PLAIN_REPLAY)
    : replayed;
}

/** A rule that only the engine knows. A lint run that did not ask the engine first is an error, not a clean file. */
export function answeredByEngine(
  ruleId: string,
  meta: Rule.RuleMetaData,
  holds: Holds,
): Rule.RuleModule {
  return {
    meta,
    create(context) {
      const { own, rules } = replayOf();
      const file = projectFile(context);
      if (!(rules.has(ruleId) && own.has(file))) {
        throw new Error(`${ruleId} runs on nitpicker's engine, which was not asked about ${file}`);
      }
      return replayedReports(ruleId, context, holds);
    },
  };
}
