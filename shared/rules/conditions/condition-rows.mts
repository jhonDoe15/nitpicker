import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { engineStepLines } from '../../engine/engine-files.mts';
import { readEngineLinesSync } from '../../engine/engine-rows.mts';
import { isUnanswered, noteEngineFailure } from '../../engine/notices/notice-scope.mts';
import { treeJson } from '../../near-duplicates/tree/json/tree-json.mts';
import { RULE_IDS } from '../../policy.mts';
import { required } from '../../values/required.mts';
import type { Finding } from '../../values/findings.mts';
import { crashFindings, type RuleCrash } from '../crashes/rule-crashes.mts';
import type { DecidedUnit, RuleContext } from './typed/decided-types.mts';

type RowPlace = { readonly unit: number; readonly line?: number };
type DecidedRow = RowPlace & {
  readonly rule: 'decided-condition';
  readonly condition: string;
  readonly verdict: 'true' | 'false';
  readonly part: 'condition' | 'operand' | 'value';
  readonly reason: string;
};
type ShorterRow = RowPlace & {
  readonly rule: 'shorter-condition';
  readonly condition: string;
  readonly form: string;
  readonly reason: string;
};
type SlipRow = RowPlace & {
  readonly rule: 'integer-slip' | 'result-slip';
  readonly text?: string;
  readonly subject: string;
  readonly fix: string;
};
type BranchRow = RowPlace & {
  readonly rule: 'duplicate-branch';
  readonly identity: string;
  readonly subject: string;
  readonly fix: string;
  readonly repeat: boolean;
};
type CrashRow = { readonly rule: string; readonly unit: number; readonly crash: string };
export type ConditionRow = DecidedRow | ShorterRow | SlipRow | BranchRow | CrashRow;
type FoundUnit = Pick<DecidedUnit, 'file' | 'name'>;
type InUnit<Found> = Omit<Found, 'unit'> & { readonly unit: FoundUnit };
export type FoundCondition = InUnit<DecidedRow>;
export type FoundShorter = InUnit<ShorterRow>;
export type FoundSlip = InUnit<SlipRow>;
type FoundBranch = InUnit<BranchRow>;

export type ConditionAnswer = {
  readonly decided: readonly FoundCondition[];
  readonly shorter: readonly FoundShorter[];
  readonly slips: readonly FoundSlip[];
  readonly branches: readonly FoundBranch[];
  readonly crashes: readonly RuleCrash[];
};

/** The rules that the engine checks in one run over the units. */
export const CONDITION_RULES: readonly string[] = [
  RULE_IDS.decidedCondition,
  RULE_IDS.duplicateBranch,
  RULE_IDS.integerSlip,
  RULE_IDS.resultSlip,
  RULE_IDS.shorterCondition,
];

const COMMAND = 'condition-rules';
const parseLine: (text: string) => ConditionRow = JSON.parse;

type UnitInput = { readonly unit: DecidedUnit; readonly rules: readonly string[] };

function stepOf(rules: readonly string[]) {
  return {
    step: COMMAND,
    tool: 'structure',
    label: 'another solver',
    unchecked: `The rules about conditions, branches and calculations (${rules.join(', ')})`,
  };
}

function unitLines({ unit, rules }: UnitInput): string {
  const { file, name, final, imports, tree } = unit;
  return `${JSON.stringify({ file, name, final, imports, rules })}\n${treeJson(tree)}`;
}

function rowsOf(lines: readonly UnitInput[], rules: readonly string[]): readonly ConditionRow[] {
  const rows = engineStepLines(
    COMMAND,
    { lines, lineOf: unitLines, environment: engineEnvironment(), step: stepOf(rules) },
    (out) => [...readEngineLinesSync(out, parseLine)],
  );
  return rows === undefined || isUnanswered(rows) ? [] : rows;
}

/** Says that the engine answered the rest of a call but none of these rules. */
export function noteConditionFailure(reason: string): void {
  noteEngineFailure(stepOf(CONDITION_RULES), `the engine failed: ${reason}`);
}

/** The rows sorted by rule, each with the unit it points to by number. */
export function answerOf(
  rows: readonly ConditionRow[],
  unitAt: (at: number) => FoundUnit | undefined,
): ConditionAnswer {
  const answer = {
    decided: Array.of<FoundCondition>(),
    shorter: Array.of<FoundShorter>(),
    slips: Array.of<FoundSlip>(),
    branches: Array.of<FoundBranch>(),
    crashes: Array.of<RuleCrash>(),
  };
  for (const row of rows) {
    const unit = required(
      unitAt(row.unit),
      `the unit ${String(row.unit)} that ${COMMAND} answered for`,
    );
    if ('crash' in row) {
      const { rule, crash } = row;
      answer.crashes.push({ rule, file: unit.file, subject: `\`${unit.name}\``, error: crash });
    } else if (row.rule === 'decided-condition') {
      answer.decided.push({ ...row, unit });
    } else if (row.rule === 'shorter-condition') {
      answer.shorter.push({ ...row, unit });
    } else if (row.rule === 'duplicate-branch') {
      answer.branches.push({ ...row, unit });
    } else {
      answer.slips.push({ ...row, unit });
    }
  }
  return answer;
}

/** What the engine finds in the units for each of the rules, and the units it crashed on. */
export function conditionAnswer(
  units: readonly DecidedUnit[],
  { rules, isExcepted }: Pick<RuleContext, 'isExcepted'> & { readonly rules: readonly string[] },
): ConditionAnswer {
  const lines = units.map((unit) => ({
    unit,
    rules:
      unit.tree.kind === 'function' ? rules.filter((rule) => !isExcepted(rule, unit.file)) : [],
  }));
  const isAsked = lines.some((line) => line.rules.length > 0);
  return answerOf(isAsked ? rowsOf(lines, rules) : [], (at) => units[at]);
}

/** A finding for each file with a unit that the rule crashed on. */
export function crashesOf(
  { crashes }: ConditionAnswer,
  rule: string,
  analyzerName: string,
): Finding[] {
  return crashFindings(
    crashes.filter((crash) => crash.rule === rule),
    analyzerName,
  );
}
