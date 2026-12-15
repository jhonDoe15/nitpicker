import {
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
import { endingCalls, type EndingCalls } from './ending-calls.mts';
import { branchEnds } from './type-text.mts';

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

function leavesBlock(text: string): boolean {
  let depth = 0;
  for (const character of text) {
    depth += depthChange(character, '{', '}');
    if (depth < 0) {
      return true;
    }
  }
  return false;
}

function conditionEnd(clean: string, open: number): number {
  return balancedEnd(clean, open, PARENTHESES);
}

function checkedNames(condition: string): string[] {
  return condition
    .split('||')
    .map((term) => NULL_TERM.exec(term.trim()))
    .flatMap((match) => (match === null ? [] : [match[1] ?? match[2] ?? '']));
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
      !leavesBlock(clean.slice(branch.end + 1, lineStart)) &&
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

// Every module of a run shares one index (see sharedSourceIndex), so the class facts endingCalls
// gathers over it are kept with it too.
const endings = new WeakMap<SourceIndex, Map<string, EndingCalls>>();

function sharedEnding(index: SourceIndex, neverReturns: readonly string[]): EndingCalls {
  const byConfig = endings.get(index) ?? new Map<string, EndingCalls>();
  const key = JSON.stringify(neverReturns);
  const ending = byConfig.get(key) ?? endingCalls(index, neverReturns);
  byConfig.set(key, ending);
  endings.set(index, byConfig);
  return ending;
}

function isNullFinding(finding: Finding): boolean {
  return finding.tool === 'spotbugs' && NULL_RULES.has(String(finding.rule));
}

/**
 * Drops SpotBugs null findings whose null value only comes from a branch that ends in a call that never
 * returns (see ending-calls.mts); `neverReturns` is the `java.neverReturns` setting.
 */
export function withoutNeverReturningNulls(
  findings: readonly unknown[],
  roots: IndexRoots | SourceIndex,
  neverReturns: readonly string[] = [],
): unknown[] {
  const candidates = findings.filter((finding) => isNullFinding(viewOf(finding)));
  if (candidates.length === 0) {
    return [...findings];
  }
  const index = 'files' in roots ? roots : sourceIndex(roots);
  const ending = sharedEnding(index, neverReturns);
  return findings.filter(
    (finding) => !candidates.includes(finding) || !isGuarded(viewOf(finding), index, ending),
  );
}
