import type { Case, Judgements, Proof, Spot, Verdict } from './manifest.mts';
import type { Finding, Observation } from './observe.mts';
import { sha256 } from './sources.mts';

export type Keyed = Finding & { readonly key: string; readonly text: string };

type Judged = {
  readonly key: string;
  readonly rule: string;
  readonly file: string;
  readonly line: number;
  readonly message: string;
  readonly verdict: Verdict | 'unjudged';
};

export type CaseRun = {
  readonly one: Case;
  readonly before: readonly Keyed[];
  readonly after: readonly Keyed[];
  readonly others: readonly Keyed[];
  readonly unread: readonly string[];
};

type CaseEvidence = {
  readonly name: string;
  readonly kind: Case['kind'];
  readonly total: number;
  readonly findings: readonly Judged[];
  readonly after: readonly Judged[];
  readonly today: readonly Judged[];
  readonly caught: boolean | undefined;
  readonly newVsToday: boolean | undefined;
  readonly silentAfterFix: boolean | undefined;
  readonly unread: readonly string[];
};

type Status = 'supported' | 'supported-seeded-only' | 'not-supported';

export type Evidence = {
  readonly id: string;
  readonly comparedWith: string;
  readonly status: Status;
  readonly reasons: readonly string[];
  readonly counts: Readonly<Record<Verdict | 'unjudged', number>>;
  readonly missed: readonly string[];
  readonly cases: readonly CaseEvidence[];
};

const JUDGED_PER_CASE = 30;
const KEY_LENGTH = 12;

function compare(first: string, second: string): number {
  if (first === second) {
    return 0;
  }
  return first < second ? -1 : 1;
}

function order(first: Keyed | Judged, second: Keyed | Judged): number {
  return (
    compare(first.file, second.file) ||
    first.line - second.line ||
    compare(first.rule, second.rule) ||
    compare(first.key, second.key)
  );
}

export function keyed(
  observed: Observation,
  lineOf: (file: string, line: number) => string,
): Keyed[] {
  const seen = new Map<string, number>();
  return observed.findings
    .toSorted((first, second) => first.line - second.line || first.column - second.column)
    .map((finding) => {
      const at = (offset: number): string =>
        finding.line > 0 ? lineOf(finding.file, finding.line + offset).trim() : '';
      const text = at(0);
      const identity = [finding.rule, finding.file, at(-1), text, at(1)].join('\0');
      const nth = seen.get(identity) ?? 0;
      seen.set(identity, nth + 1);
      return { ...finding, text, key: sha256(`${identity}\0${String(nth)}`).slice(0, KEY_LENGTH) };
    });
}

function onSpot(finding: Keyed, spots: readonly Spot[]): boolean {
  return spots.some(
    ({ file, lines: [first, last] }) =>
      finding.file === file && finding.line >= first && finding.line <= last,
  );
}

function judgedSample(findings: readonly Keyed[], spots: readonly Spot[]): Keyed[] {
  const required = findings.filter((finding) => onSpot(finding, spots));
  const rest = findings
    .filter((finding) => !onSpot(finding, spots))
    .toSorted((first, second) => compare(first.key, second.key))
    .slice(0, Math.max(0, JUDGED_PER_CASE - required.length));
  return [...required, ...rest].toSorted(order);
}

function judged(judgements: Judgements, allowed: readonly Verdict[], finding: Keyed): Judged {
  const found = judgements[finding.key]?.verdict;
  const verdict = found !== undefined && allowed.includes(found) ? found : 'unjudged';
  const { key, rule, file, line, message } = finding;
  return { key, rule, file, line, message, verdict };
}

const OWN: readonly Verdict[] = ['true', 'false', 'debatable'];
const APPEARED: readonly Verdict[] = ['other', 'same', 'false', 'debatable'];
const TODAY: readonly Verdict[] = ['same', 'unrelated'];

function caseEvidence(run: CaseRun, judgements: Judgements): CaseEvidence {
  const { one } = run;
  const findings = judgedSample(run.before, one.at).map((finding) =>
    judged(judgements, OWN, finding),
  );
  const beforeKeys = new Set(run.before.map((finding) => finding.key));
  const hitKeys = new Set(
    run.before.filter((finding) => onSpot(finding, one.at)).map((finding) => finding.key),
  );
  const stayed = run.after
    .filter((finding) => hitKeys.has(finding.key))
    .map((finding) => judged(judgements, OWN, finding));
  const appeared = run.after
    .filter((finding) => !beforeKeys.has(finding.key))
    .map((finding) => judged(judgements, APPEARED, finding));
  const today = run.others
    .filter((finding) => onSpot(finding, one.at))
    .toSorted(order)
    .map((finding) => judged(judgements, TODAY, finding));
  const sample = one.kind === 'sample';
  const caught = sample
    ? undefined
    : findings.some((finding) => hitKeys.has(finding.key) && finding.verdict === 'true');
  return {
    name: one.name,
    kind: one.kind,
    total: run.before.length,
    findings,
    after: [...stayed, ...appeared].toSorted(order),
    today,
    caught,
    newVsToday:
      caught === undefined
        ? undefined
        : caught && today.every((finding) => finding.verdict === 'unrelated'),
    silentAfterFix: sample
      ? undefined
      : stayed.length === 0 && appeared.every((finding) => finding.verdict === 'other'),
    unread: run.unread,
  };
}

function countsOf(cases: readonly CaseEvidence[]): Evidence['counts'] {
  const counts = { true: 0, false: 0, debatable: 0, same: 0, unrelated: 0, other: 0, unjudged: 0 };
  const own = cases.flatMap((one) => [...one.findings, ...one.after]);
  const today = cases.flatMap((one) => one.today);
  for (const list of [own, today]) {
    for (const { verdict } of new Map(list.map((found) => [found.key, found])).values()) {
      counts[verdict] += 1;
    }
  }
  return counts;
}

function reasonsOf(cases: readonly CaseEvidence[], counts: Evidence['counts']): string[] {
  const reasons: string[] = [];
  if (counts.unjudged > 0) {
    reasons.push(`${String(counts.unjudged)} findings are not judged`);
  }
  if (counts.false > 0) {
    reasons.push(`${String(counts.false)} findings are false`);
  }
  for (const one of cases) {
    if (one.silentAfterFix === false) {
      reasons.push(`${one.name}: still reported without the problem`);
    }
    if (one.unread.length > 0) {
      reasons.push(`${one.name}: not checked by the engine: ${one.unread.join(', ')}`);
    }
  }
  if (!cases.some((one) => one.newVsToday === true)) {
    reasons.push("no case shows a problem that today's rules miss");
  }
  return reasons;
}

function comparedWith(proof: Proof): string {
  if (proof.runner === 'effects') {
    return 'the other effects rules';
  }
  return proof.language === 'typescript'
    ? 'every other engine rule that needs no types'
    : 'every other engine rule';
}

export function evidenceOf(
  proof: Proof,
  runs: readonly CaseRun[],
  judgements: Judgements,
): Evidence {
  const cases = runs.map((run) => caseEvidence(run, judgements));
  const counts = countsOf(cases);
  const reasons = reasonsOf(cases, counts);
  const onFix = cases.some((one) => one.kind === 'fix' && one.newVsToday === true);
  const supported = onFix ? 'supported' : 'supported-seeded-only';
  return {
    id: proof.id,
    comparedWith: comparedWith(proof),
    status: reasons.length === 0 ? supported : 'not-supported',
    reasons,
    counts,
    missed: cases.filter((one) => one.caught === false).map((one) => one.name),
    cases,
  };
}

export function evidenceText(evidence: Evidence): string {
  return `${JSON.stringify(evidence, undefined, 2)}\n`;
}
