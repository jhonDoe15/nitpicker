import { appendAll } from '../../../lists/lists.mts';
import { chainOf } from '../../../traversal.mts';
import { afterEffects } from '../effect-merge.mts';
import { effectsOf, fact } from '../facts.mts';
import { chainOperands } from '../flow/sites.mts';
import type { Fact, Flow, FlowNode } from '../typed/decided-types.mts';

export type Step = {
  readonly siblings: readonly FlowNode[];
  readonly ran: number;
  readonly outcome: 'holds' | 'fails' | 'untested';
};
export type Place = { readonly step: Step; readonly above: Place | undefined };

function factsAfter(tests: readonly FlowNode[], holds: boolean, flow: Flow): Fact[] {
  let known: Fact[] = [];
  for (const test of tests) {
    const reason = `it is only reached when \`${test.text ?? 'the test before it'}\` is ${String(holds)}`;
    const told = fact(test, flow.scope, { holds, reason });
    if (told !== undefined) {
      known.push(told);
    }
    known = afterEffects(known, effectsOf([test], flow), flow.mutable);
  }
  return known;
}

function factsOfTest(test: FlowNode, holds: boolean, flow: Flow): Fact[] {
  const whole = factsAfter([test], holds, flow);
  const isJoined = test.kind === 'binary' && test.value === (holds ? '&&' : '||');
  return whole.length === 0 && isJoined ? factsAfter(chainOperands(test), holds, flow) : whole;
}

export function factsAt(place: Place | undefined, flow: Flow): Fact[] {
  const places = chainOf(place, ({ above }) => above).toReversed();
  let known: Fact[] = [];
  for (const { step } of places) {
    const isTested = step.outcome !== 'untested';
    if (isTested || known.length > 0) {
      const before = step.siblings.slice(0, step.ran);
      known = afterEffects(known, effectsOf(before, flow), flow.mutable);
      const told = isTested
        ? before.flatMap((test) => factsOfTest(test, step.outcome === 'holds', flow))
        : [];
      appendAll(known, told);
    }
  }
  return known;
}
