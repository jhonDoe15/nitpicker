import type { Member, OutlineType } from '../../../source/frames/java-members.mts';
import { parenthesisEnd } from '../source-facts/java-model.mts';
import { BRACKET_DEPTH, enclosingTypes } from './deferred-code.mts';

/**
 * How the names written in one Java file resolve: its package, its single-type imports and its
 * wildcard imports. The startup fact reads annotations through it, so a hook is recognised by its
 * qualified name rather than by a simple name any project class may reuse.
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
const ANNOTATION = /@\s*([\w$.]+)\s*/gu;
const NEXT_DECLARATOR = /^,\s*[A-Za-z_$][\w$]*\s*[=,;[]/u;
const DECLARATOR_WINDOW = 200;
const PARENTHESIS_DEPTH: Readonly<Record<string, number>> = { '(': 1, ')': -1 };
const HEADER_DEPTH_BACKWARDS: Readonly<Record<string, number>> = {
  ')': 1,
  '}': 1,
  '(': -1,
  '{': -1,
};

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

function candidates(names: Names, written: string): string[] {
  const name = written.replaceAll(/\s/gu, '');
  const imported = names.imports.get(name);
  if (name.includes('.') || imported !== undefined) {
    return [imported ?? name];
  }
  const local = names.pkg === '' ? name : `${names.pkg}.${name}`;
  return [local, ...names.wildcards.map((prefix) => `${prefix}.${name}`)];
}

/** Where the body or initializer of a member starts: its first `{` or `=` outside parentheses. */
export function bodyStart(clean: string, member: Member): number {
  const text = clean.slice(member.start, member.end);
  let depth = 0;
  for (const [offset, character] of text.split('').entries()) {
    depth += PARENTHESIS_DEPTH[character] ?? 0;
    if (depth === 0 && (character === '{' || character === '=')) {
      return member.start + offset;
    }
  }
  return member.start + text.length;
}

export function memberHeader(clean: string, member: Member): string {
  return clean.slice(member.start, bodyStart(clean, member));
}

/** Whether a field declares more than one variable, as in `static int a, b;`. */
export function declaresSeveral(clean: string, field: Member): boolean {
  let depth = 0;
  for (const [offset, character] of clean
    .slice(field.start, Number(field.end))
    .split('')
    .entries()) {
    depth += BRACKET_DEPTH[character] ?? 0;
    const at = field.start + offset;
    if (depth === 0 && NEXT_DECLARATOR.test(clean.slice(at, at + DECLARATOR_WINDOW))) {
      return true;
    }
  }
  return false;
}

/**
 * The header of a type, from the end of the previous statement or block to its opening brace.
 * Parentheses are skipped whole, so an annotation argument such as `{"a", "b"}` does not end it.
 */
export function typeHeader(clean: string, type: Pick<OutlineType, 'start'>): string {
  const end = Number(type.start);
  let depth = 0;
  for (const [back, character] of clean.slice(0, end).split('').reverse().entries()) {
    if (depth === 0 && ';{}'.includes(character)) {
      return clean.slice(end - back, end);
    }
    depth += HEADER_DEPTH_BACKWARDS[character] ?? 0;
  }
  return clean.slice(0, end);
}

/** The annotations written in a header, each with its whole balanced argument list. */
export function annotationsOf(header: string, names: Names): Annotation[] {
  return [...header.matchAll(ANNOTATION)].map((match) => {
    const name = String(match[1]);
    const after = match.index + match[0].length;
    const args =
      header.charAt(after) === '(' ? header.slice(after, parenthesisEnd(header, after) + 1) : '';
    return {
      simple: name.slice(name.lastIndexOf('.') + 1),
      qualified: candidates(names, name),
      args: args.replaceAll(/\s/gu, ''),
    };
  });
}

/** Whether a type header extends or implements anything. */
export function hasSupertypes(header: string): boolean {
  return /\b(?:extends|implements)\b/u.test(header);
}

/** Whether Lombok annotates the type or one enclosing it, so it may generate unseen accessors. */
export function lombokTouches(clean: string, names: Names, type: OutlineType): boolean {
  return enclosingTypes(type).some((at) =>
    annotationsOf(typeHeader(clean, at), names).some((annotation) =>
      annotation.qualified.some((name) => name.startsWith('lombok.')),
    ),
  );
}
