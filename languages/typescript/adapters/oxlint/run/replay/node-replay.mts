import {
  type EngineFinding,
  HAND_BACK_RULE,
} from '../../../../../../shared/engine/engine-rows.mts';
import { handBackKey, writeReplay } from '../../../../preset/eslint-plugin/replay/replay-file.mts';
import type { OxlintPlan, PlanGroup } from '../../plan/oxlint-shapes.mts';

type Conditions = EngineFinding['conditions'];

export type NodeReplay = {
  readonly rows: ReadonlyMap<string, readonly EngineFinding[]>;
  readonly plainFiles: ReadonlySet<string>;
  readonly typedFiles: ReadonlySet<string>;
  readonly plainRules: ReadonlySet<string>;
  readonly typedRules: ReadonlySet<string>;
  readonly handedBack: ReadonlySet<string>;
  readonly conditionsHold: (ruleId: string, conditions: Conditions, filename: string) => boolean;
};

type Sections = {
  readonly file: readonly string[];
  readonly rule: readonly string[];
  readonly typedFile: readonly string[];
  readonly typedRule: readonly string[];
};

const OWN_RULE_PREFIX = 'nitpicker/';
const REGEXP_RULE_PREFIX = 'regexp/';
const VITEST_RULE_PREFIX = 'vitest/';
const JEST_RULE_PREFIX = 'jest/';
const BROWSER_TEST_PREFIXES = ['cypress/', 'playwright/'];

/**
 * The rules whose engine rows the plugin host only replays, with no wrapper of its own around them:
 * own rules, eslint-plugin-regexp rules, @vitest/eslint-plugin and eslint-plugin-jest rules, ESLint
 * core rules (no namespace) and the browser-test rules, whose hints and file gates the engine applies itself. Other
 * namespaces the engine runs keep the host for the hints and file gates their wrappers add.
 */
function isNodeReplayed(ruleId: string): boolean {
  return (
    ruleId.startsWith(OWN_RULE_PREFIX) ||
    ruleId.startsWith(REGEXP_RULE_PREFIX) ||
    ruleId.startsWith(VITEST_RULE_PREFIX) ||
    ruleId.startsWith(JEST_RULE_PREFIX) ||
    BROWSER_TEST_PREFIXES.some((prefix) => ruleId.startsWith(prefix)) ||
    !ruleId.includes('/')
  );
}

function hostConditions(
  conditionsHold: NodeReplay['conditionsHold'],
): NodeReplay['conditionsHold'] {
  return (ruleId, conditions, filename) =>
    ruleId.startsWith(OWN_RULE_PREFIX)
      ? conditionsHold(ruleId, conditions, filename)
      : (conditions ?? []).length === 0;
}

function handBacksOf(findings: readonly EngineFinding[]): string[] {
  return findings
    .filter(({ rule }) => rule === HAND_BACK_RULE)
    .flatMap(({ file, message }) => message.split(',').map((ruleId) => handBackKey(file, ruleId)));
}

/**
 * Writes the replay file oxlint's plugin host and ESLint read, and keeps the rows for Node. A
 * `_HandBack` row leaves only the rules it names to their JavaScript implementation on its file.
 */
export function writtenReplay(
  file: string,
  {
    findings,
    sections,
  }: { readonly findings: readonly EngineFinding[]; readonly sections: Sections },
  conditionsHold: NodeReplay['conditionsHold'],
): NodeReplay {
  const handBack = handBacksOf(findings);
  const answers = findings.filter(({ rule }) => rule !== HAND_BACK_RULE);
  writeReplay(file, { ...sections, handBack, finding: answers.map(replayRow) });
  const rows = new Map<string, EngineFinding[]>();
  const asked = new Set(sections.rule);
  for (const finding of answers.filter(({ rule }) => asked.has(rule) && isNodeReplayed(rule))) {
    const group = rows.get(finding.file) ?? [];
    group.push(finding);
    rows.set(finding.file, group);
  }
  return {
    rows,
    plainFiles: new Set(sections.file),
    typedFiles: new Set(sections.typedFile),
    plainRules: new Set(sections.rule.filter((ruleId) => !sections.typedRule.includes(ruleId))),
    typedRules: new Set(sections.typedRule),
    handedBack: new Set(handBack),
    conditionsHold: hostConditions(conditionsHold),
  };
}

function replayRow({
  file,
  rule,
  line,
  column,
  message,
  end,
  conditions,
  offered,
}: EngineFinding): unknown[] {
  const cells: unknown[] = [end?.line, end?.column, conditions, ...(offered ?? [])];
  const kept = cells.findLastIndex((cell) => (cell ?? undefined) !== undefined) + 1;
  return [file, rule, line, column, message, ...cells.slice(0, kept)];
}

function coveredFiles(replay: NodeReplay, ruleId: string): ReadonlySet<string> | undefined {
  if (replay.typedRules.has(ruleId)) {
    return replay.typedFiles;
  }
  return replay.plainRules.has(ruleId) ? replay.plainFiles : undefined;
}

function replayable(plan: OxlintPlan, group: PlanGroup, replay: NodeReplay): string[] {
  const typed = new Set(plan.typedPluginRules);
  const program = new Set(group.programRules ?? []);
  return Object.keys(group.rules).filter(
    (ruleId) =>
      isNodeReplayed(ruleId) &&
      !typed.has(ruleId) &&
      !program.has(ruleId) &&
      coveredFiles(replay, ruleId) !== undefined,
  );
}

function isCovered(replay: NodeReplay, rules: readonly string[], file: string): boolean {
  return rules.every(
    (ruleId) =>
      coveredFiles(replay, ruleId)?.has(file) === true &&
      !replay.handedBack.has(handBackKey(file, ruleId)),
  );
}

function splitGroup(plan: OxlintPlan, group: PlanGroup, replay: NodeReplay): PlanGroup[] {
  const rules = replayable(plan, group, replay);
  if (rules.length === 0) {
    return [group];
  }
  return [
    {
      ...group,
      files: group.files.filter((file) => isCovered(replay, rules, file)),
      replayRules: rules,
    },
    { ...group, files: group.files.filter((file) => !isCovered(replay, rules, file)) },
  ].filter((part) => part.files.length > 0);
}

/**
 * Marks, per group, the engine rules whose rows Node replays: every file of the group must be one
 * the engine answered for the rule (parsed, or typed for a typed rule). Files it did not answer
 * stay in a group of their own, where oxlint's plugin host runs the rule as before.
 */
export function withNodeReplay(plan: OxlintPlan, replay: NodeReplay | undefined): OxlintPlan {
  return replay === undefined
    ? plan
    : { ...plan, groups: plan.groups.flatMap((group) => splitGroup(plan, group, replay)) };
}
