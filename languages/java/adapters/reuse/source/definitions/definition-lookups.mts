import { textAt } from '../jvm-members.mts';
import { namesOf } from '../tokens/jvm-tokens.mts';
import type { Token } from '../../jvm-reuse-types.mts';
import type { FoundMember, Structure } from '../jvm-source-types.mts';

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
  while (tokens[index + 1]?.text === '.' && tokens[index + 2] !== undefined) {
    index += 2;
  }
  return index;
}

function annotationEnd(tokens: readonly Token[], at: number): number {
  let index = nameAt(tokens, at) + 1;
  if (tokens[index]?.text !== '(') {
    return index;
  }
  let depth = 0;
  for (; index < tokens.length; index += 1) {
    depth += tokens[index]?.text === '(' ? 1 : tokens[index]?.text === ')' ? -1 : 0;
    if (depth === 0) {
      return index + 1;
    }
  }
  return index;
}

function annotatesType(tokens: readonly Token[], at: number): boolean {
  let index = annotationEnd(tokens, at);
  while (tokens[index]?.text === '@' || MODIFIERS.has(tokens[index]?.text ?? '')) {
    index = tokens[index]?.text === '@' ? annotationEnd(tokens, index) : index + 1;
  }
  return TYPE_KEYWORDS.has(tokens[index]?.text ?? '');
}

function annotationName(tokens: readonly Token[], at: number): string | undefined {
  return tokens[nameAt(tokens, at)]?.text;
}

function hasDiscoveryAnnotation(tokens: readonly Token[], { start, end }: FoundMember['member']) {
  for (let index = start; index < end; index += 1) {
    if (
      tokens[index]?.text === '@' &&
      DISCOVERED_BY.has(annotationName(tokens, index) ?? '') &&
      annotatesType(tokens, index)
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
  return `${kind ?? ''}\0${owner ?? ''}\0${name}`;
}

export function overloadCounter(found: readonly FoundMember[]): (item: FoundMember) => boolean {
  const counts = new Map<string, number>();
  for (const item of found) {
    counts.set(overloadKey(item), (counts.get(overloadKey(item)) ?? 0) + 1);
  }
  return (item) => (counts.get(overloadKey(item)) ?? 0) > 1;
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
