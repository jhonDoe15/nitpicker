import type { Member, OutlineType } from '../../../messages/java-members.mts';
import {
  PARENTHESES as PARENTHESES_UNTYPED,
  balancedEnd as balancedEndUntyped,
} from '../../../../../shared/source-text/brackets/balanced.mts';

const PARENTHESES: readonly string[] = PARENTHESES_UNTYPED;
const balancedEnd: (text: string, open: number, brackets: readonly string[]) => number =
  balancedEndUntyped;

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

/** Whether a field declares more than one variable, as in `static int a, b;`. */
export function declaresSeveral(clean: string, field: Member): boolean {
  let depth = 0;
  for (let at = field.start; at < Number(field.end); at += 1) {
    const character = clean.charAt(at);
    depth += '([{'.includes(character) ? 1 : ')]}'.includes(character) ? -1 : 0;
    if (depth === 0 && /^,\s*[A-Za-z_$][\w$]*\s*[=,;[]/u.test(clean.slice(at, at + 200))) {
      return true;
    }
  }
  return false;
}

/**
 * The header of a type, from the end of the previous statement or block to its opening brace.
 * Parentheses are skipped whole, so an annotation argument such as `{"a", "b"}` does not end it.
 */
export function typeHeader(clean: string, type: OutlineType): string {
  const end = Number(type.start);
  let depth = 0;
  let at = end - 1;
  for (; at >= 0; at -= 1) {
    const character = clean.charAt(at);
    if (depth === 0 && ';{}'.includes(character)) {
      break;
    }
    depth += ')}'.includes(character) ? 1 : '({'.includes(character) ? -1 : 0;
  }
  return clean.slice(at + 1, end);
}

/** The annotations written in a header, each with its whole balanced argument list. */
export function annotationsOf(header: string, names: Names): Annotation[] {
  return [...header.matchAll(ANNOTATION)].map((match) => {
    const name = String(match[1]);
    const after = match.index + match[0].length;
    const args =
      header.charAt(after) === '('
        ? header.slice(after, balancedEnd(header, after, PARENTHESES) + 1)
        : '';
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
