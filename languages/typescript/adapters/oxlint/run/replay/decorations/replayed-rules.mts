import type { ReplayDecoration } from '../../../../../preset/eslint-plugin/replay/decorations/replay-decoration.mts';

const OWN_RULE_PREFIX = 'nitpicker/';
const UNWRAPPED_RULE_PREFIXES = [
  OWN_RULE_PREFIX,
  '@typescript-eslint/',
  'regexp/',
  'vitest/',
  'jest/',
  'node-test/',
  'mocha/',
  'cypress/',
  'playwright/',
  'formatjs/',
];

export type ReplayDecorations = Readonly<Record<string, ReplayDecoration>>;

export function isOwnRule(ruleId: string): boolean {
  return ruleId.startsWith(OWN_RULE_PREFIX);
}

function isCoreRule(ruleId: string): boolean {
  return !ruleId.includes('/');
}

/** Rules whose JavaScript module adds nothing to the engine's rows: Node replays them as they are. */
export function isUnwrappedRule(ruleId: string): boolean {
  return isCoreRule(ruleId) || UNWRAPPED_RULE_PREFIXES.some((prefix) => ruleId.startsWith(prefix));
}

/** Whether Node can replay a rule's rows for a group: as they are, or with the decoration its wrapped module
 * recorded for the group's options and settings. */
export function isNodeReplayed(
  ruleId: string,
  decorations: ReplayDecorations | undefined,
): boolean {
  return isUnwrappedRule(ruleId) || decorations?.[ruleId] !== undefined;
}
