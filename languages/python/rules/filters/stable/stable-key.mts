import {
  STABLE_NAME,
  WORD,
  namesSecret,
} from '../../../../../shared/rules/stable-keys/stable-key-names.mts';
import { matchingClose } from '../../../../../shared/source-text/brackets/matching-close.mts';
import { leadingSpaces } from '../../../../../shared/conventions/lines.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { maskedLines } from './masked-lines.mts';

type Line = (line: number) => string | undefined;
type Site = { readonly line: number; readonly column?: number | undefined };
type Definition = { readonly at: number; readonly indent: number; readonly name: string };

const DEFINITION = /^(\s*)(?:async\s+)?def\s+(\w+)/u;
const HEADER = /^(\s*)(?:(?:async\s+)?def|class)\s+(\w+)/u;
const NAME_BASED_UUID = /\bUUID\s*\(/gu;
const OPENING = new Set(['(', '[', '{']);
const BRACKET = /[()[\]{}]/gu;

function written(lineOf: Line): string[] {
  const lines: string[] = [];
  const pending = [lineOf(1)];
  for (const text of pending) {
    if (text !== undefined) {
      lines.push(text);
      pending.push(lineOf(lines.length + 1));
    }
  }
  return lines;
}

function outerNames(code: readonly string[], from: number, indent: number): string[] {
  const names: string[] = [];
  let limit = indent;
  for (const text of code.slice(0, from).reverse()) {
    const head = HEADER.exec(text);
    if (head !== null && textOf(head[1]).length < limit) {
      names.push(textOf(head[2]));
      limit = textOf(head[1]).length;
    }
  }
  return names;
}

function bracketStep(bracket: string): number {
  return OPENING.has(bracket) ? 1 : -1;
}

function bracketDepth(text: string): number {
  return [...text.matchAll(BRACKET)].reduce((depth, [each]) => depth + bracketStep(each), 0);
}

function endOfBody(code: readonly string[], from: number, indent: number): number {
  let depth = 0;
  for (const [offset, text] of code.slice(from).entries()) {
    if (offset > 0 && depth <= 0 && text.trim() !== '' && leadingSpaces(text) <= indent) {
      return from + offset;
    }
    depth += bracketDepth(text);
  }
  return code.length;
}

function isFedToUuid(code: readonly string[], { line, column }: Site): boolean {
  if (column === undefined) {
    return false;
  }
  const text = code.join('\n');
  const at = code.slice(0, line - 1).join('\n').length + (line > 1 ? 1 : 0) + column - 1;
  return [...text.matchAll(NAME_BASED_UUID)].some((call) => {
    const open = call.index + call[0].length - 1;
    return open < at && at < matchingClose(text, open);
  });
}

function enclosingDefinition(code: readonly string[], target: number): Definition | undefined {
  const above = code.slice(0, target + 1);
  for (const [offset, text] of [...above].reverse().entries()) {
    const at = above.length - 1 - offset;
    const head = DEFINITION.exec(text);
    if (head !== null) {
      const indent = textOf(head[1]).length;
      if (at >= target || indent < leadingSpaces(code.slice(target, target + 1).join(''))) {
        return { at, indent, name: textOf(head[2]) };
      }
    }
  }
  return undefined;
}

export function derivesStableKey(lineOf: Line, site: Site): boolean {
  const source = written(lineOf);
  const code = maskedLines(source);
  const target = site.line - 1;
  const found = enclosingDefinition(code, target);
  if (found === undefined) {
    return false;
  }
  const { at, indent, name } = found;
  const end = endOfBody(code, at, indent);
  if (end <= target || !(STABLE_NAME.test(name) || isFedToUuid(code, site))) {
    return false;
  }
  const words = source.slice(at, end).join('\n').match(WORD) ?? [];
  return !namesSecret([
    ...words.filter((word) => word !== 'pass'),
    ...outerNames(code, at, indent),
  ]);
}
