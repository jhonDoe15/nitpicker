import { textAt } from '../jvm-members.mts';
import { namesOf } from '../tokens/jvm-tokens.mts';
import type { Token } from '../../jvm-reuse-types.mts';
import type { FoundMember, Structure } from '../jvm-source-types.mts';
import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

const TYPE_KEYWORDS = new Set(['class', 'interface', 'enum', 'record', 'object']);
const MEMBER_ACCESS = new Set(['.', '::']);
const DISCOVERED_BY = new Set(['Extension', 'Mojo', 'Plugin', 'AutoService']);

export function namePositions({ tokens, header }: Structure): Map<string, number[]> {
  const positions = new Map<string, number[]>();
  for (const [index, token] of tokens.entries()) {
    for (const name of index < header.end ? [] : namesOf(token)) {
      const found = positions.get(name) ?? [];
      found.push(index);
      positions.set(name, found);
    }
  }
  return positions;
}

export function usedLocally(
  positions: ReadonlyMap<string, number[]>,
  { name, member }: FoundMember,
): boolean {
  return (positions.get(name) ?? []).some((index) => index < member.start || index >= member.end);
}

const PARENTHESIS_DEPTH = new Map([
  ['(', 1],
  [')', -1],
]);
const MODIFIERS = new Set([
  'public',
  'protected',
  'private',
  'static',
  'final',
  'abstract',
  'sealed',
  'open',
]);

function nameAt(tokens: readonly Token[], at: number): number {
  let index = at + 1;
  for (const [offset, token] of tokens.slice(at + 2).entries()) {
    const position = at + 2 + offset;
    if (position !== index + 1) {
      continue;
    }
    if (token.text !== '.' || tokens[position + 1] === undefined) {
      break;
    }
    index += 2;
  }
  return index;
}

function annotationEnd(tokens: readonly Token[], at: number): number {
  const index = nameAt(tokens, at) + 1;
  if (tokens[index]?.text !== '(') {
    return index;
  }
  let depth = 0;
  for (const [offset, token] of tokens.slice(index).entries()) {
    depth += PARENTHESIS_DEPTH.get(token.text) ?? 0;
    if (depth === 0) {
      return index + offset + 1;
    }
  }
  return tokens.length;
}

function annotatesType(tokens: readonly Token[], at: number): boolean {
  const start = annotationEnd(tokens, at);
  let index = start;
  for (const [offset, token] of tokens.slice(start).entries()) {
    if (start + offset < index) {
      continue;
    }
    if (token.text === '@') {
      index = annotationEnd(tokens, index);
    } else if (MODIFIERS.has(token.text)) {
      index += 1;
    } else {
      break;
    }
  }
  return TYPE_KEYWORDS.has(textAt(tokens, index));
}

function annotationName(tokens: readonly Token[], at: number): string {
  return textAt(tokens, nameAt(tokens, at));
}

function hasDiscoveryAnnotation(
  tokens: readonly Token[],
  { start, end }: FoundMember['member'],
): boolean {
  for (const [offset, token] of tokens.slice(start, end).entries()) {
    if (
      token.text === '@' &&
      DISCOVERED_BY.has(annotationName(tokens, start + offset)) &&
      annotatesType(tokens, start + offset)
    ) {
      return true;
    }
  }
  return false;
}

export function isEntry(
  found: FoundMember,
  mainTypes: ReadonlySet<string>,
  tokens: readonly Token[],
): boolean {
  if (!found.type) {
    return found.name === 'main';
  }
  return mainTypes.has(found.name) || hasDiscoveryAnnotation(tokens, found.member);
}

function overloadKey({ owner, name, kind }: FoundMember): string {
  return [kind, owner, name].join('\0');
}

export function overloadCounter(found: readonly FoundMember[]): (item: FoundMember) => boolean {
  const counts = new Map<string, number>();
  for (const item of found) {
    counts.set(overloadKey(item), (counts.get(overloadKey(item)) ?? 0) + 1);
  }
  return (item) => present(counts.get(overloadKey(item))) > 1;
}

export function declaredTypes(tokens: readonly Token[]): Set<string> {
  return new Set(
    tokens.flatMap((token, index) =>
      TYPE_KEYWORDS.has(token.text) &&
      !MEMBER_ACCESS.has(tokens[index - 1]?.text ?? '') &&
      tokens[index + 1]?.kind === 'identifier'
        ? [textAt(tokens, index + 1)]
        : [],
    ),
  );
}
