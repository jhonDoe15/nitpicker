import type {
  BehaviourAnswer,
  Release,
} from '../../../../shared/library-behaviours/library-behaviours.mts';
import {
  caretIndex,
  FIRST_RELEASE,
  isEmpty,
  overlap,
  releaseAfter,
  releaseOf,
  spansAnswer,
  type VersionSpan,
} from '../../../../shared/library-behaviours/version-spans.mts';

type Clause = {
  readonly release: Release;
  readonly parts: readonly number[];
  readonly wildcard: boolean;
};
type Written = { readonly operator: string; readonly version: string; readonly build: string };

const CLAUSE = /^(~=|==|!=|<=|>=|<|>|=|\^|~)?\s*v?(\d+(?:\.\d+){0,2})(\.\*)?([^\d\s]\S*)?$/u;
const EXACT = new Set(['==', '=', '']);
const BUILD = /^(?:[-_.]?(?:alpha|beta|post|dev|rc|a|b|c)\d*)*(?:\+[\w.]+)?$/u;

const SPANS: Readonly<Record<string, (clause: Clause) => VersionSpan>> = {
  '>=': ({ release }) => ({ from: release }),
  '>': ({ release }) => ({ from: releaseAfter(release, 2) }),
  '<': ({ release }) => ({ from: FIRST_RELEASE, before: release }),
  '<=': ({ release }) => ({ from: FIRST_RELEASE, before: releaseAfter(release, 2) }),
  '~=': ({ release, parts }) => ({ from: release, before: releaseAfter(parts, parts.length - 2) }),
  '^': ({ release, parts }) => ({ from: release, before: releaseAfter(parts, caretIndex(parts)) }),
  '~': ({ release, parts }) => ({
    from: release,
    before: releaseAfter(parts, Math.min(parts.length - 1, 1)),
  }),
  '!=': () => ({ from: FIRST_RELEASE }),
};

function exactSpan({ release, parts, wildcard }: Clause): VersionSpan {
  return { from: release, before: releaseAfter(release, wildcard ? parts.length - 1 : 2) };
}

function isReadable({ operator, version, build }: Written): boolean {
  if (version === '' || (operator === '~=' && !version.includes('.'))) {
    return false;
  }
  return EXACT.has(operator) ? BUILD.test(build) : build === '';
}

function clauseSpan(clause: string): VersionSpan | undefined {
  const [, operator = '', version = '', wildcard, build = ''] = CLAUSE.exec(clause) ?? [];
  if (!isReadable({ operator, version, build })) {
    return undefined;
  }
  const parts = version.split('.').map(Number);
  const read = { release: releaseOf(parts), parts, wildcard: wildcard !== undefined };
  return EXACT.has(operator) ? exactSpan(read) : SPANS[operator]?.(read);
}

function spanOf(clauses: readonly string[]): VersionSpan | undefined {
  let span: VersionSpan = { from: FIRST_RELEASE };
  for (const clause of clauses) {
    const read = clauseSpan(clause.trim());
    if (read === undefined) {
      return undefined;
    }
    span = overlap(span, read);
  }
  return isEmpty(span) ? undefined : span;
}

export function behaviourSpans(versions: string): VersionSpan[] {
  return versions
    .split('||')
    .map((range) => spanOf(range.trim().split(/\s+/u)))
    .filter((span) => span !== undefined);
}

export function answerWithin(spans: readonly VersionSpan[], versions: string): BehaviourAnswer {
  const declared = spanOf(versions.split(','));
  return declared === undefined ? 'unknown' : spansAnswer([declared], spans);
}
