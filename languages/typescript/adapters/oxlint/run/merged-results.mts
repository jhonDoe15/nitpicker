import type { LintResult, OxlintPlan, Translation } from '../plan/oxlint-shapes.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { messageIdResolver } from '../oxlint-translation.mts';

export function mergeResults(results: readonly LintResult[]): LintResult[] {
  const byFile = new Map<string, LintResult['messages'][number][]>();
  for (const result of results) {
    const messages = byFile.get(result.filePath);
    if (messages === undefined) {
      byFile.set(result.filePath, [...result.messages]);
    } else {
      appendAll(messages, result.messages);
    }
  }
  return [...byFile]
    .sort(([left], [right]) => left.localeCompare(right))
    .map(([filePath, messages]) => ({ filePath, messages: messages.sort(byPosition) }));
}

function byPosition(
  left: LintResult['messages'][number],
  right: LintResult['messages'][number],
): number {
  return (
    left.line - right.line ||
    left.column - right.column ||
    String(left.ruleId).localeCompare(String(right.ruleId)) ||
    left.message.localeCompare(right.message)
  );
}

export function namingOf(
  plan: OxlintPlan,
  ruleNames: Translation['ruleNames'],
  neutralized: ReadonlyMap<string, ReadonlySet<string>>,
): {
  readonly ruleNames: Translation['ruleNames'];
  readonly messageIdOf: ReturnType<typeof messageIdResolver>;
  readonly ruleMessages: OxlintPlan['ruleMessages'];
  readonly neutralized: ReadonlyMap<string, ReadonlySet<string>>;
} {
  return {
    ruleNames,
    messageIdOf: messageIdResolver(plan.ruleMessages),
    ruleMessages: plan.ruleMessages,
    neutralized,
  };
}
