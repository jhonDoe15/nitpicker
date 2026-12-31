import { withMessage } from '../../../../shared/messages/advice/finding-advice.mts';
import { withoutCauses } from '../../../../shared/rules/stability/untouched-cause.mts';
import { required } from '../../../../shared/values/required.mts';
import type { ChangedMetric, Compared } from '../model/compare-types.mts';
import type { TrackedFinding } from '../model/finding-types.mts';

type Patch = {
  readonly i: number;
  readonly message?: string;
  readonly advice?: { readonly message: string; readonly allowedForm: string | null };
  readonly heldAtBase?: number;
  readonly classification?: string;
};

type Answer = {
  readonly error?: string;
  readonly new: readonly Patch[];
  readonly unchanged: readonly Patch[];
  readonly changed: readonly (readonly [Patch, number])[];
  readonly resolved: readonly number[];
};

const NOT_RUN_FIELDS = new Set(['toolNotRun', 'notRunScope', 'notRunIdentityPrefix']);

function advised(finding: TrackedFinding, advice: NonNullable<Patch['advice']>): TrackedFinding {
  const allowedForm = advice.allowedForm ?? undefined;
  const worded = withMessage(finding, { message: advice.message, allowedForm });
  return { ...finding, ...worded } as TrackedFinding;
}

function patched(head: readonly TrackedFinding[], patch: Patch): TrackedFinding {
  const original = required(head[patch.i], 'head finding');
  const message = patch.message ?? original.message;
  let finding = original;
  if (patch.advice !== undefined) {
    const { allowedForm, exception, exceptionList, ...rest } = original;
    finding = advised({ ...rest, message: original.message }, patch.advice);
  }
  if (patch.classification !== undefined) {
    const kept = Object.entries(finding).filter(([field]) => !NOT_RUN_FIELDS.has(field));
    finding = {
      ...Object.fromEntries(kept),
      tool: finding.tool,
      rule: finding.rule,
      path: finding.path,
      identity: finding.identity,
      classification: patch.classification,
      message,
    };
  }
  if (finding.message !== message) {
    finding = { ...finding, message };
  }
  return patch.heldAtBase === undefined ? finding : { ...finding, heldAtBase: patch.heldAtBase };
}

function changedMetric(base: TrackedFinding, head: TrackedFinding): ChangedMetric {
  const before = required(base.metric, 'base metric');
  const after = required(head.metric, 'head metric');
  return {
    tool: head.tool,
    rule: head.rule,
    path: head.path,
    symbol: head.symbol,
    identity: head.identity,
    message: head.message,
    metric: after.name,
    baseValue: before.value,
    headValue: after.value,
    delta: after.value - before.value,
  };
}

function withoutCause(findings: readonly TrackedFinding[]): TrackedFinding[] {
  const cleaned = withoutCauses({ findings })['findings'] ?? [];
  return cleaned as TrackedFinding[];
}

export function comparedFrom(
  text: string,
  base: readonly TrackedFinding[],
  head: readonly TrackedFinding[],
): Compared {
  const answer = JSON.parse(text) as Answer;
  if (answer.error !== undefined) {
    throw new Error(answer.error);
  }
  return {
    newFindings: withoutCause(answer.new.map((patch) => patched(head, patch))),
    resolvedFindings: withoutCause(answer.resolved.map((at) => required(base[at], 'base'))),
    unchangedFindings: withoutCause(answer.unchanged.map((patch) => patched(head, patch))),
    changedMetrics: answer.changed.map(([patch, at]) =>
      changedMetric(required(base[at], 'base finding'), patched(head, patch)),
    ),
  };
}
