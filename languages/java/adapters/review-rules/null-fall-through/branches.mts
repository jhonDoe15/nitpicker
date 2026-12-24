import { textAt } from '../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from '../hidden-fields/own-regions.mts';
import { isField, initialises } from './fields.mts';
import { useText } from './use-text.mts';
import { frameAt, startsNewLine } from '../max-value-sums/source/source-file.mts';
import { blockBranch, statementStop } from '../value-checks/scan.mts';
import type { Branch } from '../value-checks/scan.mts';
import type { BareSource, SourceFile, Span } from '../max-value-sums/sum-types.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';

export type FallThrough = {
  readonly line: number;
  readonly use: string;
  readonly name: string;
  readonly method: string;
};

const LEAVES = new Set(['return', 'throw', 'break', 'continue', 'exitProcess', 'error', 'TODO']);
const ASSIGNMENTS = new Set(['=', '+=', '-=', '*=', '/=']);
const UNBOXING = new Set(['-', '*', '/', '%', '<', '>', '<=', '>=', '++', '--']);
const REQUIRE_NON_NULL = new Set(['requireNonNull', 'requireNotNull', 'checkNotNull']);
const NULL_CHECKS = new Set(['==', '!=', '===', '!==']);
const GUARDS = new Set(['instanceof', 'is']);
const NULLABLE_EXTENSIONS = new Set([
  'orEmpty',
  'isNullOrEmpty',
  'isNullOrBlank',
  'toString',
  'hashCode',
  'equals',
  'let',
  'also',
  'run',
  'takeIf',
  'takeUnless',
]);
const OPERAND_COUNT = 3;
const STATEMENT_STARTS = new Set([';', '{', '}']);

function nullCheck(
  source: BareSource,
  { from, to }: Span,
): { name: string; at: number } | undefined {
  const texts = source.tokens.slice(from, to).map(({ text }) => text);
  const member = texts[0] === 'this' && texts[1] === '.' ? 2 : 0;
  const [first, operator, last] = texts.slice(member);
  if (texts.length - member !== OPERAND_COUNT || operator !== '==') {
    return undefined;
  }
  if (last === 'null') {
    return { name: String(first), at: from + member };
  }
  return first === 'null' && member === 0 ? { name: String(last), at: from + 2 } : undefined;
}

function statementEnd(source: BareSource, from: number): number {
  const { index, ends } = statementStop(source, from);
  return ends && !source.kotlin ? index + 1 : index;
}

function branchOf(source: BareSource, open: number): Branch {
  const start = partnerAt(source, open) + 1;
  const block = blockBranch(source, start);
  if (block !== undefined) {
    return block;
  }
  const end = statementEnd(source, start);
  return { from: start, to: end, next: end };
}

function exitsAt(tokens: readonly Token[], index: number): boolean {
  const text = textAt(tokens, index);
  if (textAt(tokens, index - 1) === '.') {
    return text === 'exit' && textAt(tokens, index - 2) === 'System';
  }
  return LEAVES.has(text);
}

function assignsAt(tokens: readonly Token[], index: number, name: string): boolean {
  return (
    textAt(tokens, index) === name &&
    ASSIGNMENTS.has(textAt(tokens, index + 1)) &&
    textAt(tokens, index - 1) !== '.'
  );
}

function leaves(source: BareSource, { from, to }: Span, name: string): boolean {
  const { tokens } = source;
  return [...tokens.slice(from, to).keys()].some(
    (offset) => exitsAt(tokens, from + offset) || assignsAt(tokens, from + offset, name),
  );
}

function calls(source: BareSource, { from, to }: Span): { names: Set<string>; acts: boolean } {
  const { tokens } = source;
  const names = new Set<string>();
  let acts = false;
  for (const [offset, { text, kind }] of tokens.slice(from, to).entries()) {
    const index = from + offset;
    const callee = tokens[index - 1];
    if (text === '(' && callee?.kind === 'identifier') {
      names.add(callee.text);
      acts = true;
    }
    acts ||= kind === 'operator' && (ASSIGNMENTS.has(text) || text === '++' || text === '--');
  }
  return { names, acts };
}

function isListed(tokens: readonly Token[], index: number): boolean {
  return (
    ['(', ','].includes(textAt(tokens, index - 1)) && [')', ','].includes(textAt(tokens, index + 1))
  );
}

function isDirectArgument(source: BareSource, index: number): boolean {
  const { tokens } = source;
  const open = openerAt(source, index);
  return (
    isListed(tokens, index) &&
    textAt(tokens, open) === '(' &&
    tokens[open - 1]?.kind === 'identifier'
  );
}

function isArithmetic(tokens: readonly Token[], side: number, other: number): boolean {
  const text = textAt(tokens, side);
  return UNBOXING.has(text) || (text === '+' && tokens[other]?.kind === 'number');
}

function isDereferenced({ tokens, kotlin }: BareSource, index: number): boolean {
  const after = textAt(tokens, index + 1);
  if (after === '.') {
    return !(kotlin && NULLABLE_EXTENSIONS.has(textAt(tokens, index + 2)));
  }
  return after === '[' || (kotlin && after === '!!');
}

function isIterated(source: BareSource, index: number): boolean {
  const { tokens } = source;
  const open = openerAt(source, index);
  return (
    textAt(tokens, index - 1) === ':' &&
    textAt(tokens, open - 1) === 'for' &&
    textAt(tokens, open) === '('
  );
}

function isUnboxed(tokens: readonly Token[], index: number): boolean {
  return isArithmetic(tokens, index - 1, index - 2) || isArithmetic(tokens, index + 1, index + 2);
}

function isPassed(source: BareSource, index: number, calledNames: ReadonlySet<string>): boolean {
  const callee = textAt(source.tokens, openerAt(source, index) - 1);
  return (
    isDirectArgument(source, index) && (REQUIRE_NON_NULL.has(callee) || calledNames.has(callee))
  );
}

function kindOfUse(source: BareSource, index: number, calledNames: ReadonlySet<string>): boolean {
  return (
    isDereferenced(source, index) ||
    isIterated(source, index) ||
    isUnboxed(source.tokens, index) ||
    isPassed(source, index, calledNames)
  );
}

function isOwnMention(tokens: readonly Token[], index: number, name: string): boolean {
  if (textAt(tokens, index) !== name) {
    return false;
  }
  return textAt(tokens, index - 1) !== '.' || textAt(tokens, index - 2) === 'this';
}

function isSettled(tokens: readonly Token[], index: number): boolean {
  const after = textAt(tokens, index + 1);
  return (
    ASSIGNMENTS.has(after) ||
    NULL_CHECKS.has(after) ||
    NULL_CHECKS.has(textAt(tokens, index - 1)) ||
    GUARDS.has(after)
  );
}

function verdictAt(
  source: BareSource,
  index: number,
  { name, calledNames }: { name: string; calledNames: ReadonlySet<string> },
): 'stop' | 'use' | undefined {
  if (!isOwnMention(source.tokens, index, name)) {
    return undefined;
  }
  if (isSettled(source.tokens, index)) {
    return 'stop';
  }
  return kindOfUse(source, index, calledNames) ? 'use' : undefined;
}

function firstUse(
  source: BareSource,
  { from, to }: Span,
  names: { name: string; calledNames: ReadonlySet<string> },
): number | undefined {
  for (const offset of source.tokens.slice(from, to).keys()) {
    const index = from + offset;
    const verdict = verdictAt(source, index, names);
    if (verdict !== undefined) {
      return verdict === 'use' ? index : undefined;
    }
  }
  return undefined;
}

function startsStatement(source: BareSource, index: number): boolean {
  const { tokens, kotlin } = source;
  const previous = tokens[index - 1];
  return (
    previous === undefined ||
    STATEMENT_STARTS.has(previous.text) ||
    (kotlin && startsNewLine(tokens, index) && previous.text !== 'else')
  );
}

export function findFallThroughs(source: SourceFile): FallThrough[] {
  const { tokens, partner, opener } = source;
  return [...tokens.keys()].flatMap((index): FallThrough[] => {
    const open = index + 1;
    const close = partnerAt(source, open);
    const block = openerAt(source, index);
    if (
      tokens[index]?.text !== 'if' ||
      tokens[open]?.text !== '(' ||
      close < 0 ||
      block < 0 ||
      tokens[block]?.text !== '{' ||
      !startsStatement(source, index)
    ) {
      return [];
    }
    const check = nullCheck(source, { from: open + 1, to: close });
    if (check === undefined || tokens[check.at]?.kind !== 'identifier') {
      return [];
    }
    const branch = branchOf(source, open);
    const { names, acts } = calls(source, branch);
    const quiet = initialises(names) && isField(source, check);
    if (
      tokens[branch.next]?.text === 'else' ||
      !acts ||
      quiet ||
      leaves(source, branch, check.name)
    ) {
      return [];
    }
    const used = firstUse(
      source,
      { from: branch.next, to: partnerAt(source, block) },
      { name: check.name, calledNames: names },
    );
    return used === undefined
      ? []
      : [
          {
            line: tokens[index].line,
            use: useText(source, used),
            name: check.name,
            method: frameAt(source, index)?.name ?? '',
          },
        ];
  });
}
