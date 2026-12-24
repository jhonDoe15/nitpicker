import { helperNote } from '../../../logic/models/helper-note.mts';
import { hasModels } from '../../../logic/models/models.mts';
import { decidingFactWithin, relevantFacts, solveFacts } from '../../../logic/sync/solve-facts.mts';
import { namesOf } from '../facts.mts';
import type { SolverBudget } from '../../../logic/typed/solver-types.mts';
import type { Term, Verdict } from '../../../logic/typed/term-types.mts';
import type { Fact, FlowNode, Scan } from '../typed/decided-types.mts';

type Decision = {
  readonly verdict: Verdict;
  readonly basis: readonly Fact[];
  readonly query: Term;
};
type Proof = { readonly verdict: Verdict; readonly solver: SolverBudget };

export const VALUE_PART = 'value';
const MAX_CHECKS = 200;
const TOGETHER = 'the conditions before it decide it together';

function isDecided(value: unknown): value is 'true' | 'false' {
  return value === 'true' || value === 'false';
}

export function reasonFor(facts: readonly Fact[], query: Term, { verdict, solver }: Proof): string {
  const deciding = decidingFactWithin(solver, { facts, query, verdict });
  const decidingTerm = deciding !== undefined && 'term' in deciding ? deciding.term : undefined;
  const terms = decidingTerm === undefined ? [query] : [query, decidingTerm];
  return `${deciding?.reason ?? TOGETHER}${helperNote(terms)}`;
}

function provingFacts(
  known: readonly Fact[],
  query: Term,
  { verdict, solver }: Proof,
): readonly Fact[] | undefined {
  const own = known.filter(({ assertion }) => !assertion);
  if (own.length === known.length) {
    return known;
  }
  const alone = solveFacts(
    own.map(({ term }) => term),
    query,
    solver,
  );
  if (alone === verdict) {
    return own;
  }
  return verdict === 'false' ? undefined : known;
}

function isUndecidedYet(scan: Scan, node: FlowNode, seen: ReadonlySet<FlowNode>): boolean {
  return (
    !seen.has(node) &&
    scan.found.every((reported) => reported.node !== node) &&
    seen.size < MAX_CHECKS
  );
}

function solved(scan: Scan, known: readonly Fact[], query: Term): Decision | undefined {
  const verdict = solveFacts(
    known.map(({ term }: Fact) => term),
    query,
    scan.solver,
  );
  if (!isDecided(verdict)) {
    return undefined;
  }
  const basis = provingFacts(known, query, { verdict, solver: scan.solver });
  return basis === undefined ? undefined : { verdict, basis, query };
}

export function decide(
  scan: Scan,
  node: FlowNode,
  {
    facts,
    part,
    query,
  }: { readonly facts: readonly Fact[]; readonly part: string; readonly query: Term | undefined },
): Decision | undefined {
  const seen = part === VALUE_PART ? scan.coerced : scan.checked;
  if (query === undefined || !isUndecidedYet(scan, node, seen)) {
    return undefined;
  }
  const known = relevantFacts(facts, namesOf(node));
  if (known.length === 0 && !hasModels([query])) {
    return undefined;
  }
  seen.add(node);
  return solved(scan, known, query);
}
