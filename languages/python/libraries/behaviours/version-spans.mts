import type { BehaviourAnswer } from '../../../../shared/library-behaviours/library-behaviours.mts';

type Release = readonly [major: number, minor: number, patch: number];
type Clause = {
  readonly release: Release;
  readonly parts: readonly number[];
  readonly wildcard: boolean;
};

export type VersionSpan = { readonly from: Release; readonly before?: Release };

const CLAUSE = /^(~=|==|!=|<=|>=|<|>|=|\^|~|)\s*v?(\d+(?:\.\d+){0,2})(\.\*)?(\S*)$/u;
const EXACT = new Set(['==', '=', '']);
const BUILD = /^(?:[-_.]?(?:a|alpha|b|beta|rc|c|dev|post)[-_.]?\d*)*(?:\+[\w.]+)?$/u;
const START: Release = [0, 0, 0];

function releaseOf([major = 0, minor = 0, patch = 0]: readonly number[]): Release {
  return [major, minor, patch];
}

function after(parts: readonly number[], index: number): Release {
  return releaseOf([...parts.slice(0, index), (parts[index] ?? 0) + 1]);
}

function isBefore(left: Release, right: Release): boolean {
  const index = left.findIndex((part, position) => part !== right[position]);
  return index !== -1 && Number(left[index]) < Number(right[index]);
}

function caretIndex(parts: readonly number[]): number {
  const index = parts.findIndex((part) => part > 0);
  return index === -1 ? parts.length - 1 : index;
}

const SPANS: Readonly<Record<string, (clause: Clause) => VersionSpan>> = {
  '>=': ({ release }) => ({ from: release }),
  '>': ({ release }) => ({ from: after(release, 2) }),
  '<': ({ release }) => ({ from: START, before: release }),
  '<=': ({ release }) => ({ from: START, before: after(release, 2) }),
  '~=': ({ release, parts }) => ({ from: release, before: after(parts, parts.length - 2) }),
  '^': ({ release, parts }) => ({ from: release, before: after(parts, caretIndex(parts)) }),
  '~': ({ release, parts }) => ({
    from: release,
    before: after(parts, Math.min(parts.length - 1, 1)),
  }),
  '!=': () => ({ from: START }),
};

function exactSpan({ release, parts, wildcard }: Clause): VersionSpan {
  return { from: release, before: after(release, wildcard ? parts.length - 1 : 2) };
}

function clauseSpan(clause: string): VersionSpan | undefined {
  const [, operator = '', version = '', wildcard, build = ''] = CLAUSE.exec(clause) ?? [];
  const exact = EXACT.has(operator);
  const parts = version.split('.').map(Number);
  if (version === '' || (exact ? !BUILD.test(build) : build !== '')) {
    return undefined;
  }
  if (operator === '~=' && parts.length === 1) {
    return undefined;
  }
  const read = { release: releaseOf(parts), parts, wildcard: wildcard !== undefined };
  return exact ? exactSpan(read) : SPANS[operator]?.(read);
}

function overlap(left: VersionSpan, right: VersionSpan): VersionSpan {
  const from = isBefore(left.from, right.from) ? right.from : left.from;
  const before =
    left.before === undefined || (right.before !== undefined && isBefore(right.before, left.before))
      ? right.before
      : left.before;
  return before === undefined ? { from } : { from, before };
}

function isEmpty({ from, before }: VersionSpan): boolean {
  return before !== undefined && !isBefore(from, before);
}

function spanOf(clauses: readonly string[]): VersionSpan | undefined {
  let span: VersionSpan = { from: START };
  for (const clause of clauses) {
    const read = clauseSpan(clause.trim());
    if (read === undefined) {
      return undefined;
    }
    span = overlap(span, read);
  }
  return isEmpty(span) ? undefined : span;
}

function isInside(inner: VersionSpan, outer: VersionSpan): boolean {
  const shared = overlap(inner, outer);
  return JSON.stringify(shared) === JSON.stringify(inner);
}

export function behaviourSpans(versions: string): VersionSpan[] {
  return versions
    .split('||')
    .map((range) => spanOf(range.trim().split(/\s+/u)))
    .filter((span) => span !== undefined);
}

export function answerWithin(spans: readonly VersionSpan[], versions: string): BehaviourAnswer {
  const declared = spanOf(versions.split(','));
  if (declared === undefined) {
    return 'unknown';
  }
  if (spans.some((span) => isInside(declared, span))) {
    return 'holds';
  }
  return spans.every((span) => isEmpty(overlap(declared, span))) ? 'differs' : 'unknown';
}
