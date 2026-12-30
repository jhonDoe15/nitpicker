import {
  type EngineFinding,
  HAND_BACK_RULE,
} from '../../../../../../shared/engine/engine-rows.mts';
import { listOf, parseJson } from '../../../../../../shared/values/readers.mts';
import { handBackKey, writeReplay } from '../../../../preset/eslint-plugin/replay/replay-file.mts';
import type { OxlintPlan, PlanGroup } from '../../plan/oxlint-shapes.mts';
import type { TypeAwareAnswers } from '../type-aware/type-aware-answers.mts';
import { isNodeReplayed, isOwnRule } from './decorations/replayed-rules.mts';

type Conditions = EngineFinding['conditions'];

export type NodeReplay = {
  readonly rows: ReadonlyMap<string, readonly EngineFinding[]>;
  readonly plainFiles: ReadonlySet<string>;
  readonly typedFiles: ReadonlySet<string>;
  readonly plainRules: ReadonlySet<string>;
  readonly typedRules: ReadonlySet<string>;
  readonly handedBack: ReadonlySet<string>;
  readonly conditionsHold: (ruleId: string, conditions: Conditions, filename: string) => boolean;
  readonly typeAware?: TypeAwareAnswers | undefined;
};

type Sections = {
  readonly file: readonly string[];
  readonly ownFile: readonly string[];
  readonly rule: readonly string[];
  readonly typedFile: readonly string[];
  readonly typedRule: readonly string[];
};

function hostConditions(
  conditionsHold: NodeReplay['conditionsHold'],
): NodeReplay['conditionsHold'] {
  return (ruleId, conditions, filename) =>
    isOwnRule(ruleId)
      ? conditionsHold(ruleId, conditions, filename)
      : (conditions ?? []).length === 0;
}

function handBacksOf(findings: readonly EngineFinding[]): string[] {
  return findings
    .filter(({ rule }) => rule === HAND_BACK_RULE)
    .flatMap(({ file, message }) => message.split(',').map((ruleId) => handBackKey(file, ruleId)));
}

type Answered = {
  readonly findings: readonly EngineFinding[];
  readonly sections: Sections;
  readonly typeAware?: TypeAwareAnswers | undefined;
};

/** Writes the replay file oxlint's plugin host and ESLint read, and keeps the rows for Node. */
export function writtenReplay(
  file: string,
  answered: Answered,
  conditionsHold: NodeReplay['conditionsHold'],
): NodeReplay {
  const { findings, sections } = answered;
  const answers = findings.filter(({ rule }) => rule !== HAND_BACK_RULE);
  writeReplay(file, {
    ...sections,
    handBack: handBacksOf(findings),
    finding: answers.map(replayRow),
  });
  return nodeReplay(answered, conditionsHold);
}

/**
 * The rows by file. A `_HandBack` row leaves only the rules it names to their JavaScript implementation, or to the
 * type-aware pass, on its file.
 */
export function nodeReplay(
  { findings, sections, typeAware }: Answered,
  conditionsHold: NodeReplay['conditionsHold'],
): NodeReplay {
  const rows = new Map<string, EngineFinding[]>();
  const asked = new Set(sections.rule);
  const answers = findings.filter(({ rule }) => asked.has(rule));
  const typedAnswers = typeAware?.rows ?? [];
  for (const finding of [
    ...answers,
    ...typedAnswers.filter(({ rule }) => rule !== HAND_BACK_RULE),
  ]) {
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
    handedBack: new Set(handBacksOf([...findings, ...typedAnswers])),
    conditionsHold: hostConditions(conditionsHold),
    typeAware,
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
  if (replay.typeAware?.rules.has(ruleId) === true) {
    return replay.typeAware.files;
  }
  if (replay.typedRules.has(ruleId)) {
    return replay.typedFiles;
  }
  return replay.plainRules.has(ruleId) ? replay.plainFiles : undefined;
}

type Split = {
  readonly replay: NodeReplay;
  readonly typed: ReadonlySet<string>;
  readonly partly: ReadonlySet<unknown>;
};

function replayable(group: PlanGroup, { replay, typed }: Split): string[] {
  const program = new Set(group.programRules ?? []);
  return Object.keys(group.rules).filter(
    (ruleId) =>
      isNodeReplayed(ruleId, group.replayDecorations) &&
      (!typed.has(ruleId) || replay.typeAware?.rules.has(ruleId) === true) &&
      !program.has(ruleId) &&
      coveredFiles(replay, ruleId) !== undefined,
  );
}

function partlyAnswered({ handedBack }: NodeReplay): ReadonlySet<unknown> {
  return new Set([...handedBack].map((key) => listOf(parseJson(key))[0]));
}

function unansweredRules(
  { replay, partly }: Split,
  rules: readonly string[],
): (file: string) => readonly string[] {
  const answers = new Map(rules.map((ruleId) => [ruleId, coveredFiles(replay, ruleId)]));
  const answered = [...new Set(answers.values())];
  return (file) => {
    const absent = new Set(answered.filter((files) => files?.has(file) !== true));
    const handsBack = partly.has(file);
    return absent.size === 0 && !handsBack
      ? []
      : rules.filter(
          (ruleId) =>
            absent.has(answers.get(ruleId)) ||
            (handsBack && replay.handedBack.has(handBackKey(file, ruleId))),
        );
  };
}

function splitGroup(group: PlanGroup, split: Split): PlanGroup[] {
  const rules = replayable(group, split);
  if (rules.length === 0) {
    return [group];
  }
  const unanswered = unansweredRules(split, rules);
  const parts = Map.groupBy(group.files, (file) => unanswered(file).join(','));
  return [...parts].map(([left, files]) => {
    const kept = new Set(left.split(','));
    const replayRules = rules.filter((ruleId) => !kept.has(ruleId));
    return { ...group, files, ...(replayRules.length === 0 ? {} : { replayRules }) };
  });
}

/**
 * Marks, per group, the engine rules whose rows Node replays: every file of the group must be one
 * the engine answered for the rule (parsed, or typed for a typed rule). Files that lack the answer
 * to some rules get a group of their own, where oxlint's plugin host runs just those rules.
 */
export function withNodeReplay(plan: OxlintPlan, replay: NodeReplay | undefined): OxlintPlan {
  if (replay === undefined) {
    return plan;
  }
  const typed = new Set(plan.typedPluginRules);
  const split = { replay, typed, partly: partlyAnswered(replay) };
  return { ...plan, groups: plan.groups.flatMap((group) => splitGroup(group, split)) };
}
