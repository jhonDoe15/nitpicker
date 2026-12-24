import { annotationsEnd, textAt } from '../jvm-members.mts';
import { NAME_PARTS } from './declaration-words.mts';
import type { ImportEntry, Token } from '../../jvm-reuse-types.mts';
import type { Header } from '../jvm-source-types.mts';
import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

type Tokens = readonly Token[];

function isNamePart(token: Token | undefined): boolean {
  return NAME_PARTS.has(token?.kind ?? '') || token?.text === '*';
}

function dottedName(tokens: Tokens, index: number): { parts: string[]; end: number } {
  const parts: string[] = [];
  const positions = [index];
  for (const position of positions) {
    if (isNamePart(tokens[position])) {
      parts.push(textAt(tokens, position));
      positions.push(...(tokens[position + 1]?.text === '.' ? [position + 2] : []));
    }
  }
  const last = present(positions.at(-1));
  return { parts, end: isNamePart(tokens[last]) ? last + 1 : Math.max(index, last - 1) };
}

function aliasAt(tokens: Tokens, index: number): string | undefined {
  return tokens[index]?.text === 'as' && tokens[index + 1]?.kind === 'identifier'
    ? textAt(tokens, index + 1)
    : undefined;
}

function importAt(tokens: Tokens, index: number): { entry: ImportEntry; end: number } {
  const isStatic = tokens[index + 1]?.text === 'static';
  const { parts, end } = dottedName(tokens, index + (isStatic ? 2 : 1));
  const alias = aliasAt(tokens, end);
  const wildcard = parts.at(-1) === '*';
  return {
    entry: {
      path: (wildcard ? parts.slice(0, -1) : parts).join('.'),
      wildcard,
      static: isStatic,
      ...(alias === undefined ? {} : { alias }),
    },
    end: alias === undefined ? end : end + 2,
  };
}

function headerStep(tokens: Tokens, header: Header, index: number): number | undefined {
  const text = textAt(tokens, index);
  if (text === 'package') {
    const { parts, end } = dottedName(tokens, index + 1);
    header.packageName = parts.join('.');
    return end;
  }
  if (text === 'import') {
    const { entry, end } = importAt(tokens, index);
    header.imports.push(entry);
    return end;
  }
  return text === ';' ? index + 1 : undefined;
}

export function readHeader(tokens: Tokens, close: Int32Array): Header {
  const header: Header = { packageName: '', imports: [], end: 0 };
  const positions = [0];
  for (const position of positions) {
    const next = headerStep(tokens, header, annotationsEnd(tokens, close, position));
    if (next !== undefined) {
      header.end = next;
      positions.push(next);
    }
  }
  return header;
}
