import type { Member, OutlineType } from '../../../messages/java-members.mts';

/**
 * How the names written in one Java file resolve: its package, its single-type imports and its
 * wildcard imports. The startup fact reads annotations and supertypes through it, so a hook is
 * recognised by its qualified name rather than by a simple name any project class may reuse.
 */
export type Names = {
  readonly pkg: string;
  readonly imports: ReadonlyMap<string, string>;
  readonly wildcards: readonly string[];
};

/** An annotation as written: the qualified names it may stand for, and its argument text. */
export type Annotation = {
  readonly simple: string;
  readonly qualified: readonly string[];
  readonly args: string;
};

const PACKAGE = /^\s*package\s+([\w$.]+)\s*;/mu;
const IMPORT = /\bimport\s+([\w$.]+?)(\.\*)?\s*;/gu;
const ANNOTATION = /@\s*([\w$.]+)\s*(\((?:[^()]|\([^()]*\))*\))?/gu;
const GENERIC = /<[^<>]*>/gu;
const EXTENDS = /\bextends\s+(.*?)(?=\bimplements\b|$)/su;
const IMPLEMENTS = /\bimplements\s+(.*)$/su;

export function namesOf(clean: string): Names {
  const imports = new Map<string, string>();
  const wildcards: string[] = [];
  for (const [, name = '', star] of clean.matchAll(IMPORT)) {
    if (star === undefined) {
      imports.set(name.slice(name.lastIndexOf('.') + 1), name);
    } else {
      wildcards.push(name);
    }
  }
  return { pkg: PACKAGE.exec(clean)?.[1] ?? '', imports, wildcards };
}

/** The qualified names a type name written in a file can stand for. */
export function candidates(names: Names, written: string): string[] {
  const name = written.replaceAll(/\s/gu, '');
  const imported = names.imports.get(name);
  if (name.includes('.') || imported !== undefined) {
    return [imported ?? name];
  }
  const local = names.pkg === '' ? name : `${names.pkg}.${name}`;
  return [local, ...names.wildcards.map((prefix) => `${prefix}.${name}`)];
}

/** The text between the end of the previous statement or block and an offset. */
export function statementBefore(clean: string, offset: number): string {
  const before = clean.slice(0, offset);
  const cut = Math.max(before.lastIndexOf(';'), before.lastIndexOf('{'), before.lastIndexOf('}'));
  return before.slice(cut + 1);
}

/** Where the body or initializer of a member starts: its first `{` or `=` outside parentheses. */
export function bodyStart(clean: string, member: Member): number {
  let depth = 0;
  let at = member.start;
  for (; at < clean.length && at !== member.end; at += 1) {
    const character = clean.charAt(at);
    depth += character === '(' ? 1 : character === ')' ? -1 : 0;
    if (depth === 0 && (character === '{' || character === '=')) {
      break;
    }
  }
  return at;
}

export function memberHeader(clean: string, member: Member): string {
  return clean.slice(member.start, bodyStart(clean, member));
}

export function typeHeader(clean: string, type: OutlineType): string {
  return statementBefore(clean, Number(type.start));
}

export function annotationsOf(header: string, names: Names): Annotation[] {
  return [...header.matchAll(ANNOTATION)].map(([, name = '', args = '']) => ({
    simple: name.slice(name.lastIndexOf('.') + 1),
    qualified: candidates(names, name),
    args: args.replaceAll(/\s/gu, ''),
  }));
}

function withoutGenerics(text: string): string {
  const plain = text.replaceAll(GENERIC, '');
  return plain === text ? plain : withoutGenerics(plain);
}

export function directSupertypes(header: string): string[] {
  const plain = withoutGenerics(header);
  const listed = [EXTENDS.exec(plain)?.[1], IMPLEMENTS.exec(plain)?.[1]];
  return listed
    .flatMap((list) => (list ?? '').split(','))
    .map((name) => name.trim())
    .filter(Boolean);
}

export function qualifiedName(pkg: string, type: OutlineType): string {
  const chain: string[] = [];
  for (let at: OutlineType | undefined = type; at !== undefined; at = at.parent) {
    chain.unshift(at.name);
  }
  return [pkg, ...chain].filter(Boolean).join('.');
}
