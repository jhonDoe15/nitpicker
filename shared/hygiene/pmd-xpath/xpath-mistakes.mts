import { escapeRegExp } from '../../paths/glob.mts';
import { PMD_JAVA_NODE_NAMES } from './pmd-node-names.mts';
import { textOf } from '../../values/readers.mts';

const SINGLE_ITEM_FUNCTIONS =
  /(?<![\w:$.-])(?:fn:)?(?:string|lower-case|upper-case|starts-with|ends-with|contains|matches|normalize-space)\s*\(/gu;
const ANCESTOR_UNIT = /ancestor(?:-or-self)?::CompilationUnit\s*\/\//gu;
const MULTI_CHILD_STEP =
  /\b(FormalParameters|ArgumentList|ClassBody|Block)\s*\/\s*([A-Z]\w*|\*)(?!\w)(?!\s*[[(])/gu;
const KEYWORDS = new Set([
  'and',
  'or',
  'eq',
  'ne',
  'lt',
  'le',
  'gt',
  'ge',
  'return',
  'in',
  'then',
  'else',
  'satisfies',
  'not',
]);
const SCAN_PREVIEW_LENGTH = 24;
const PATH_CHARACTERS = /[\w:@./*$-]/u;
const OPENING = new Set(['(', '[', '{']);
const CLOSING = new Set([')', ']', '}']);
const OPERATOR_BEFORE_PATH = new Set(['(', '[', ',', '=', '!', '<', '>', '|', '+', '-', '?']);

function previousWord(xpath: string, end: number): string {
  const before = xpath.slice(0, end);
  const match = /([\w-]+)\s*$/u.exec(before);
  return match === null || before[match.index - 1] === '$' ? '' : textOf(match[1]);
}

function startsAbsolutePath(xpath: string, index: number): boolean {
  if (xpath[index - 1] === '/') {
    return false;
  }
  const before = xpath.slice(0, index).trimEnd();
  const last = before.slice(-1);
  return (
    OPERATOR_BEFORE_PATH.has(last) ||
    (/\w/u.test(last) && KEYWORDS.has(previousWord(xpath, before.length)))
  );
}

function predicateDepths(xpath: string): number[] {
  const depths: number[] = [];
  let depth = 0;
  for (const character of xpath) {
    if (character === ']') {
      depth = Math.max(0, depth - 1);
    }
    depths.push(depth);
    if (character === '[') {
      depth += 1;
    }
  }
  return depths;
}

export function predicateScans(xpath: string): string[] {
  const depths = predicateDepths(xpath);
  const absolute = [...xpath.matchAll(/\//gu)]
    .filter(({ index }) => (depths[index] ?? 0) > 0 && startsAbsolutePath(xpath, index))
    .map(({ index }) => xpath.slice(index).split(/[\s\][)]/u)[0] ?? '')
    .filter((path) => path.includes('//'))
    .map((path) => path.slice(0, SCAN_PREVIEW_LENGTH));
  const ancestors = [...xpath.matchAll(ANCESTOR_UNIT)]
    .filter(({ index }) => (depths[index] ?? 0) > 0)
    .map(() => 'ancestor::CompilationUnit//');
  return [...absolute, ...ancestors];
}

const BRACKET = /[()[\]{}]/gu;

function closingParenthesis(xpath: string, open: number): number {
  let depth = 0;
  for (const { 0: character, index } of xpath.slice(open).matchAll(BRACKET)) {
    depth += OPENING.has(character) ? 1 : -1;
    if (depth === 0) {
      return open + index;
    }
  }
  return -1;
}

function topLevelOf(text: string): string {
  let depth = 0;
  let result = '';
  for (const character of text) {
    depth = CLOSING.has(character) ? Math.max(0, depth - 1) : depth;
    result += depth === 0 ? character : ' ';
    depth += OPENING.has(character) ? 1 : 0;
  }
  return result;
}

function unguardedSteps(operand: string, xpath: string): string[] {
  return [...topLevelOf(operand).matchAll(MULTI_CHILD_STEP)]
    .map((match) => `${textOf(match[1])}/${textOf(match[2])}`)
    .filter((step) => {
      const [parent = '', child = ''] = step.split('/');
      const guard = new RegExp(
        `count\\(\\s*[^()]*${escapeRegExp(parent)}\\s*/\\s*${escapeRegExp(child)}\\s*\\)\\s*(?:=|eq)\\s*1\\b`,
        'u',
      );
      return !guard.test(xpath);
    });
}

function functionArguments(xpath: string): string[] {
  return [...xpath.matchAll(SINGLE_ITEM_FUNCTIONS)].flatMap((match) => {
    const open = match.index + match[0].length - 1;
    const close = closingParenthesis(xpath, open);
    return close === -1 ? [] : [xpath.slice(open + 1, close)];
  });
}

function splitArguments(text: string): string[] {
  const flat = topLevelOf(text);
  const parts: string[] = [];
  let from = 0;
  for (const { index } of flat.matchAll(/,/gu)) {
    parts.push(text.slice(from, index));
    from = index + 1;
  }
  return [...parts, text.slice(from)];
}

function comparisonOperands(xpath: string): string[] {
  return [...xpath.matchAll(/\s(?:eq|ne)\s/gu)].flatMap((match) => {
    const { index } = match;
    const left = /([\w:@./*$-]+)$/u.exec(xpath.slice(0, index))?.[1] ?? '';
    const right = /^\s*([\w:@./*$-]+)(?!\s*[[(])/u.exec(xpath.slice(index + match[0].length));
    const rightText = right?.[1] ?? '';
    const afterRight = xpath.slice(index + match[0].length + (right?.[0].length ?? 0)).trimStart();
    return [left, afterRight.startsWith('[') || afterRight.startsWith('(') ? '' : rightText];
  });
}

export function severalNodeUses(xpath: string): string[] {
  const operands = [
    ...functionArguments(xpath).flatMap(splitArguments),
    ...comparisonOperands(xpath),
  ].filter((operand) => PATH_CHARACTERS.test(operand));
  return [...new Set(operands.flatMap((operand) => unguardedSteps(operand, xpath)))];
}

// An element name PMD has no node type for selects nothing and raises no message, so the branch is
// dead. Capitalised names after `$`, `@`, a word or a single `:` are variables, attributes or
// prefixed names, and a name before `(` is a function or a kind test.
const ELEMENT_NAME = /(?<![\w$@.-])(?<!(?<!:):)([A-Z]\w*)(?![\w(:-])/gu;

export function unknownNodeNames(xpath: string): string[] {
  const names = [...xpath.matchAll(ELEMENT_NAME)].map(({ 1: name }) => textOf(name));
  return [...new Set(names.filter((name) => !PMD_JAVA_NODE_NAMES.has(name)))];
}
