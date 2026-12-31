import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { engineStepLines } from '../../engine/engine-files.mts';
import { readEngineLinesSync } from '../../engine/engine-rows.mts';
import { isUnanswered } from '../../engine/notices/notice-scope.mts';
import { treeJson } from '../../near-duplicates/tree/json/tree-json.mts';
import { required } from '../../values/required.mts';
import type { Finding } from '../../values/findings.mts';
import { crashFindings, type RuleCrash } from '../crashes/rule-crashes.mts';
import type { DecidedUnit, RuleContext } from '../decided/typed/decided-types.mts';

type FoundRow = {
  readonly unit: number;
  readonly line?: number;
  readonly condition: string;
  readonly verdict: 'true' | 'false';
  readonly part: 'condition' | 'operand' | 'value';
  readonly reason: string;
};
type CrashRow = { readonly unit: number; readonly crash: string };
export type FoundCondition = Omit<FoundRow, 'unit'> & { readonly unit: DecidedUnit };

type ConditionAnswer = {
  readonly found: readonly FoundCondition[];
  readonly crashes: readonly Finding[];
};

const COMMAND = 'condition-rules';
const STEP = {
  step: COMMAND,
  tool: 'structure',
  label: 'another solver',
  unchecked: 'Conditions that the code before them decides (decided-condition)',
};

const NOTHING: ConditionAnswer = { found: [], crashes: [] };
const parseLine: (text: string) => FoundRow | CrashRow = JSON.parse;

type UnitInput = { readonly unit: DecidedUnit; readonly excepted: readonly string[] };

function unitLines({ unit, excepted }: UnitInput): string {
  const { file, name, final, imports, tree } = unit;
  return `${JSON.stringify({ file, name, final, imports, excepted })}\n${treeJson(tree)}`;
}

/** The conditions the engine finds in the units, and a finding for each file with a unit it crashed on. */
export function foundConditions(
  units: readonly DecidedUnit[],
  { rule, analyzerName, isExcepted }: RuleContext & { readonly rule: string },
): ConditionAnswer {
  const lines = units.map((unit) => ({
    unit,
    excepted: unit.tree.kind === 'function' && !isExcepted(rule, unit.file) ? [] : [rule],
  }));
  if (lines.every(({ excepted }) => excepted.length > 0)) {
    return NOTHING;
  }
  const rows = engineStepLines(
    COMMAND,
    { lines, lineOf: unitLines, environment: engineEnvironment(), step: STEP },
    (out) => [...readEngineLinesSync(out, parseLine)],
  );
  if (rows === undefined || isUnanswered(rows)) {
    return NOTHING;
  }
  const crashes: RuleCrash[] = [];
  const found: FoundCondition[] = [];
  for (const row of rows) {
    const unit = required(
      units[row.unit],
      `the unit ${String(row.unit)} that ${COMMAND} answered for`,
    );
    if ('crash' in row) {
      crashes.push({ rule, file: unit.file, subject: `\`${unit.name}\``, error: row.crash });
    } else {
      found.push({ ...row, unit });
    }
  }
  return { found, crashes: crashFindings(crashes, analyzerName) };
}
