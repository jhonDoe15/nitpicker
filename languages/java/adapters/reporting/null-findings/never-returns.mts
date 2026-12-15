import {
  closing,
  lastCode,
  lineText,
  methodAt,
  offsetOfLine,
  type JavaSource,
  type Member,
} from '../source-facts/java-model.mts';
import {
  PARENTHESES as PARENTHESES_UNTYPED,
  balancedEnd as balancedEndUntyped,
  depthChange as depthChangeUntyped,
} from '../../../../../shared/source-text/brackets/balanced.mts';
import { escapeRegExp as escapeRegExpUntyped } from '../../../../../shared/paths/glob.mts';
import { sourceIndex, type IndexRoots, type SourceIndex } from '../source-facts/source-index.mts';
import { viewOf, type Finding } from '../source-facts/finding-view.mts';
import { endingCalls, type EndingCalls } from './ending-calls/ending-calls.mts';
import { branchEnds, openBraces } from './ending-calls/type-text.mts';

const PARENTHESES: readonly string[] = PARENTHESES_UNTYPED;
const balancedEnd: (text: string, open: number, brackets: readonly string[]) => number =
  balancedEndUntyped;
const depthChange: (character: string, left: string, right: string) => number = depthChangeUntyped;
const escapeRegExp: (value: string) => string = escapeRegExpUntyped;

const NULL_RULES = new Set([
  'NP_NULL_ON_SOME_PATH',
  'NP_NULL_ON_SOME_PATH_EXCEPTION',
  'NP_NULL_PARAM_DEREF',
  'NP_NULL_PARAM_DEREF_NONVIRTUAL',
  'NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS',
]);
const IF_KEYWORD = /\bif\s*\(/gu;
const NULL_TERM = /^\(*\s*(?:([\w$.]+)\s*==\s*null|null\s*==\s*([\w$.]+))\s*\)*$/u;

function bodyOf(clean: string, member: Member): string {
  return clean.slice(member.bodyStart + 1, member.end);
}

const OR = '||';
const SWITCH_HEAD = /\bswitch\s*\([^{};]*\)\s*$/u;

/** Whether the `if` at `at` runs on every path to `use`: it is a plain statement (not an `else if`, a
 * `case` entry or the body of another `if` or loop) of a block that encloses the use and is not a
 * `switch` body, whose other cases can reach the use without it. */
function runsBefore(clean: string, member: Member, [at, use]: readonly [number, number]): boolean {
  const block = openBraces(clean, member.bodyStart, at).reduce(
    (inner, brace) => Math.max(inner, brace),
    member.bodyStart,
  );
  return (
    /[;{}]$/u.test(clean.slice(0, at).trimEnd()) &&
    closing(clean, block) > use &&
    !SWITCH_HEAD.test(clean.slice(member.bodyStart, block))
  );
}

function conditionEnd(clean: string, open: number): number {
  return balancedEnd(clean, open, PARENTHESES);
}

/** The names a condition checks against `null` in a term of its outermost `||`: a check inside
 * parentheses under an `&&` does not make the branch run whenever the name is null. */
function checkedNames(condition: string): string[] {
  let depth = 0;
  const outer = condition
    .split('')
    .map((character) => {
      depth += depthChange(character, '(', ')');
      return depth === 0 ? character : ' ';
    })
    .join('');
  const cuts = [...outer.matchAll(/\|\|/gu)].map((match) => match.index);
  return [-OR.length, ...cuts]
    .map((start, place) => condition.slice(start + OR.length, cuts[place] ?? condition.length))
    .map((term) => NULL_TERM.exec(term.trim()))
    .flatMap((match) => (match === null ? [] : match.slice(1).filter(Boolean)));
}

function guardedBefore(
  source: JavaSource,
  member: Member,
  location: { file: string; line: number; ending: EndingCalls; variable: string | undefined },
): boolean {
  const { clean } = source;
  const lineStart = offsetOfLine(clean, location.line);
  const used = lineText(clean, location.line);
  const body = bodyOf(clean, member);
  const base = member.bodyStart + 1;
  return [...body.matchAll(IF_KEYWORD)].some((match) => {
    const open = base + match.index + match[0].length - 1;
    const close = conditionEnd(clean, open);
    const branch = branchEnds(clean, close + 1);
    const names = checkedNames(clean.slice(open + 1, close));
    return (
      branch.end < lineStart &&
      runsBefore(clean, member, [base + match.index, lineStart]) &&
      location.ending.endsBranch({ file: location.file, source, at: branch.start }, branch.text) &&
      names.some(
        (name) =>
          (location.variable === undefined
            ? used.includes(name)
            : name.split('.').at(-1) === location.variable.split('.').at(-1)) &&
          !new RegExp(`(?<![\\w$.])${escapeRegExp(name)}\\s*=(?!=)`, 'u').test(
            clean.slice(branch.end, lineStart),
          ),
      )
    );
  });
}

function isGuarded(finding: Finding, index: SourceIndex, ending: EndingCalls): boolean {
  const line = finding.location?.line;
  const file = typeof finding.path === 'string' ? finding.path : '';
  const source = index.source(file);
  if (source === undefined || typeof line !== 'number') {
    return false;
  }
  const method = methodAt(source, lastCode(source.clean, line));
  return (
    method !== undefined &&
    guardedBefore(source, method, { file, line, ending, variable: finding.variable })
  );
}

function isNullFinding(finding: Finding): boolean {
  return finding.tool === 'spotbugs' && NULL_RULES.has(String(finding.rule));
}

export type NullFacts = { readonly index: SourceIndex; readonly ending: EndingCalls };

/** The source index and never-returning-call facts of one run. They are built the first time a module
 * has a null finding to check, and the run's other modules reuse them. */
export function lazyNullFacts(roots: IndexRoots, neverReturns: readonly string[]): () => NullFacts {
  let built: NullFacts | undefined;
  return () => {
    if (built === undefined) {
      const index = sourceIndex(roots);
      built = { index, ending: endingCalls(index, neverReturns) };
    }
    return built;
  };
}

/**
 * Drops SpotBugs null findings whose null value only comes from a branch that ends in a call that never
 * returns (see ending-calls/ending-calls.mts); `neverReturns` is the `java.neverReturns` setting,
 * read only when `facts` are not built yet.
 */
export function withoutNeverReturningNulls(
  findings: readonly unknown[],
  facts: IndexRoots | (() => NullFacts),
  neverReturns: readonly string[] = [],
): unknown[] {
  const candidates = new Set(findings.filter((finding) => isNullFinding(viewOf(finding))));
  if (candidates.size === 0) {
    return [...findings];
  }
  const { index, ending } = (
    typeof facts === 'function' ? facts : lazyNullFacts(facts, neverReturns)
  )();
  return findings.filter(
    (finding) => !(candidates.has(finding) && isGuarded(viewOf(finding), index, ending)),
  );
}
