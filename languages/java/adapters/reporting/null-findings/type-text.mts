// Facts read off Java source text around type bodies: the statements of a block, the methods a body
// declares, the supertypes a header names, and whether a `{` opens a type body. class-lineage.mts and
// ending-calls.mts use them to tell whether a call can only reach one method.
import { closing, lineText, offsetOfLine } from '../source-facts/java-model.mts';
import { escapeRegExp as escapeRegExpUntyped } from '../../../../../shared/paths/glob.mts';
import {
  PARENTHESES as PARENTHESES_UNTYPED,
  balancedEnd as balancedEndUntyped,
} from '../../../../../shared/source-text/brackets/balanced.mts';

const escapeRegExp: (value: string) => string = escapeRegExpUntyped;
const PARENTHESES: readonly string[] = PARENTHESES_UNTYPED;
const IF_KEYWORD = /\bif\s*\(/gu;
const balancedEnd: (text: string, open: number, brackets: readonly string[]) => number =
  balancedEndUntyped;

const TYPE_HEADER = /(?<![\w$.])(?:class|interface|enum|record)\s+[A-Za-z_$]/u;
const ANONYMOUS = /\bnew\s+[\w$.]+\s*(?:<[^;{}()]*>)?\s*$/u;

/** The text with nested blocks blanked, so only the statements of the block itself are left. */
export function topLevel(text: string): string {
  let depth = 0;
  let kept = '';
  for (const character of text) {
    depth -= character === '}' ? 1 : 0;
    kept += depth === 0 || character === '{' || character === '}' ? character : ' ';
    depth += character === '{' ? 1 : 0;
  }
  return kept;
}

/** How many methods of that name a type body declares, with or without a body. A field initializer
 * such as `new name(` counts too, which only makes the caller more careful. */
export function declaredIn(
  clean: string,
  [open, end]: readonly [number, number],
  name: string,
): number {
  const declaration = new RegExp(`(?:[\\w$]|[>\\]])\\s+${escapeRegExp(name)}\\s*\\(`, 'gu');
  return [...topLevel(clean.slice(open + 1, end)).matchAll(declaration)].length;
}

export function withoutGenerics(text: string): string {
  let depth = 0;
  let kept = '';
  for (const character of text) {
    depth += character === '<' ? 1 : 0;
    kept += depth === 0 ? character : ' ';
    depth -= character === '>' ? 1 : 0;
  }
  return kept;
}

/** The simple names after `implements` (or after an interface's `extends`). */
export function implemented(header: string, keyword: RegExp): string[] {
  const names = keyword.exec(withoutGenerics(header))?.[1] ?? '';
  return names
    .split(',')
    .map((name) => name.trim().slice(name.trim().lastIndexOf('.') + 1))
    .filter(Boolean);
}

/** The `{` still open between `from` and `to`. */
export function openBraces(clean: string, from: number, to: number): number[] {
  const open: number[] = [];
  for (let index = from; index < to; index += 1) {
    if (clean[index] === '{') {
      open.push(index);
    } else if (clean[index] === '}') {
      open.pop();
    }
  }
  return open;
}

/** Whether the `{` opens a type body: a class, interface, enum or record, or `new Type(...) {`. */
export function opensType(clean: string, brace: number): boolean {
  const before = clean.slice(0, brace).trimEnd();
  const cut = Math.max(before.lastIndexOf(';'), before.lastIndexOf('{'), before.lastIndexOf('}'));
  if (TYPE_HEADER.test(before.slice(cut + 1))) {
    return true;
  }
  // The `(` that matches the closing `)` before the brace, found by walking the reversed text.
  const reversed = [...before].reverse().join('');
  const open = before.length - 1 - balancedEnd(reversed, 0, [')', '(']);
  return before.endsWith(')') && ANONYMOUS.test(before.slice(0, Math.max(open, 0)));
}

/** How many entries a comma list has, commas inside the given brackets not counting. Only an empty
 * text has none: a string literal is blanked to spaces, so `fail("x")` still has one. */
export function listLength(text: string, opens: string, closes: string): number {
  let depth = 0;
  let commas = 0;
  for (const character of text) {
    depth += Number(opens.includes(character)) - Number(closes.includes(character));
    commas += Number(character === ',' && depth === 0);
  }
  return text === '' ? 0 : commas + 1;
}

export function parameterCount(header: string): number {
  const open = header.indexOf('(');
  const parameters = header.slice(open + 1, balancedEnd(header, open, PARENTHESES)).trim();
  return listLength(parameters, '(<[', ')>]');
}

/** The modifiers written before a declaration keyword such as `class`, back to the statement before. */
export function modifiersBefore(clean: string, start: number): string {
  const before = clean.slice(0, start);
  const cut = Math.max(before.lastIndexOf(';'), before.lastIndexOf('{'), before.lastIndexOf('}'));
  return before.slice(cut + 1);
}

/** The branch an `if` or `else` runs from `from`: a block, or one statement. */
export function branchEnds(
  clean: string,
  from: number,
): { text: string; start: number; end: number } {
  const start = clean.slice(from).search(/\S/u) + from;
  if (clean[start] === '{') {
    const end = closing(clean, start);
    return { text: clean.slice(start + 1, end), start: start + 1, end };
  }
  const end = clean.indexOf(';', start);
  return { text: clean.slice(start, end), start, end };
}

/** The `(` of the `if` on the line a null finding is about. With two guards on one line only the one
 * that checks `checked` against `null` is, and when that cannot be told, there is none. */
export function guardAt(clean: string, line: number, checked?: string): number | undefined {
  const start = offsetOfLine(clean, line);
  const opens = [...lineText(clean, line).matchAll(IF_KEYWORD)].map(
    (keyword) => start + keyword.index + keyword[0].length - 1,
  );
  const value = String.raw`(?:this\s*\.\s*)?${escapeRegExp(checked ?? '')}`;
  const named = new RegExp(String.raw`^\s*(?:${value}\s*==\s*null|null\s*==\s*${value})\s*$`, 'u');
  const candidates =
    opens.length > 1 && checked !== undefined
      ? opens.filter((open) =>
          named.test(clean.slice(open + 1, balancedEnd(clean, open, PARENTHESES))),
        )
      : opens;
  return candidates.length === 1 ? candidates[0] : undefined;
}

/** `"a.b.C.m"` entries by their class, nested classes spelled with `.` or `$`: `a.b.C` -> `m`. */
export function owners(configured: readonly string[]): Map<string, Set<string>> {
  const found = new Map<string, Set<string>>();
  for (const entry of configured) {
    const cut = entry.lastIndexOf('.');
    const owner = entry.slice(0, cut).replaceAll('$', '.');
    found.set(owner, new Set([...(found.get(owner) ?? []), entry.slice(cut + 1)]));
  }
  return found;
}
