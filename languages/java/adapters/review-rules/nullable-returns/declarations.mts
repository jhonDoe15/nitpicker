import { lastOf } from '../../../../../shared/lists/lists.mts';
import { textAt } from '../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from '../hidden-fields/own-regions.mts';
import { between, forward, splitTopLevel } from '../max-value-sums/source/source-file.mts';
import { walkWhile } from './model/walk.mts';
import { MODIFIERS, NOT_TYPES, methodsOf } from './model/methods.mts';
import type { MethodInfo } from './model/methods.mts';
import type { Frame, SourceFile } from '../max-value-sums/sum-types.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';

export type Nullable = { readonly why: 'return' | 'local' | 'javadoc'; readonly line: number };

export type ClassInfo = {
  readonly name: string;
  readonly qualified: string;
  readonly nested: boolean;
  readonly open: number;
  readonly derived: boolean;
  readonly methods: readonly MethodInfo[];
  readonly fields: ReadonlyMap<string, string>;
};

export type Declared = {
  readonly name: string;
  readonly type: string;
  readonly at: number;
  readonly index: number;
};

const TYPE_KEYWORDS = new Set(['class', 'interface', 'enum', 'record']);
const QUALIFIED_STEP = -2;
const AFTER_NAME = new Set(['=', ';', ':', ',', ')']);
const BEFORE_DECLARATION = new Set([';', '{', '}', '(', 'final', ')']);
const BACKWARD_ANGLES: ReadonlyMap<string, number> = new Map(Object.entries({ '>': 1, '<': -1 }));

export function enclosingOpeners(opener: Int32Array, index: number): number[] {
  const chain = [openerAt({ opener }, index)];
  for (const open of chain) {
    if (open >= 0) {
      chain.push(openerAt({ opener }, open));
    }
  }
  return chain.filter((open) => open >= 0);
}

function qualifiedStart(tokens: readonly Token[], last: number): number {
  return walkWhile(
    last,
    QUALIFIED_STEP,
    (start) => tokens[start - 1]?.text === '.' && tokens[start - 2]?.kind === 'identifier',
  );
}

function genericOpen(tokens: readonly Token[], close: number): number {
  const steps = [{ at: close, depth: 0 }];
  for (const { at, depth } of steps) {
    const text = textAt(tokens, at);
    if (at >= 0 && !(depth === 1 && text === '<')) {
      steps.push({ at: at - 1, depth: depth + (BACKWARD_ANGLES.get(text) ?? 0) });
    }
  }
  return lastOf(steps, { at: close, depth: 0 }).at;
}

export function typeBefore(tokens: readonly Token[], nameIndex: number): Declared | undefined {
  const last = nameIndex - 1;
  const at = tokens[last]?.text === '>' ? genericOpen(tokens, last) - 1 : last;
  const type = tokens[at];
  const name = tokens[nameIndex];
  if (type?.kind !== 'identifier' || NOT_TYPES.has(type.text) || name === undefined) {
    return undefined;
  }
  return { name: name.text, type: type.text, at: qualifiedStart(tokens, at), index: nameIndex };
}

function followsBoundary(tokens: readonly Token[], at: number, member: boolean): boolean {
  const before = tokens[at - 1];
  if (before === undefined) {
    return false;
  }
  const annotated = before.kind === 'identifier' && textAt(tokens, at - 2) === '@';
  return BEFORE_DECLARATION.has(before.text) || annotated || (member && MODIFIERS.has(before.text));
}

function declarationAt(source: SourceFile, index: number, member = false): Declared | undefined {
  const { tokens } = source;
  if (tokens[index]?.kind !== 'identifier' || !AFTER_NAME.has(textAt(tokens, index + 1))) {
    return undefined;
  }
  const declared = typeBefore(tokens, index);
  return declared !== undefined && followsBoundary(tokens, declared.at, member)
    ? declared
    : undefined;
}

export function declaredIn(source: SourceFile, frame: Frame): Declared[] {
  const { tokens, partner } = source;
  const close = partnerAt(source, frame.open);
  const params = splitTopLevel(source, { from: frame.open + 1, to: close }).flatMap((span) => {
    const declared = typeBefore(tokens, span.to - 1);
    return declared === undefined ? [] : [{ ...declared, index: frame.open }];
  });
  const locals = tokens
    .slice(frame.body.from, frame.body.to)
    .flatMap((_, offset) => declarationAt(source, frame.body.from + offset) ?? []);
  return [...params, ...locals];
}

function classBody(source: SourceFile, keyword: number): number {
  for (const { index } of forward(source, keyword + 2)) {
    const text = source.tokens[index]?.text;
    if (text === '{') {
      return index;
    }
    if (text === ';') {
      return -1;
    }
  }
  return -1;
}

function fieldsOf(source: SourceFile, open: number): Map<string, string> {
  const { tokens, partner, opener } = source;
  const fields = new Map<string, string>();
  for (const index of between(open + 1, partnerAt(source, open))) {
    const declared = opener[index] === open ? declarationAt(source, index, true) : undefined;
    const after = tokens[index + 1]?.text;
    if (declared !== undefined && (after === '=' || after === ';')) {
      fields.set(declared.name, declared.type);
    }
  }
  return fields;
}

function enclosingName(source: SourceFile, found: readonly ClassInfo[], open: number): string {
  const byOpen = new Map(found.map((cls) => [cls.open, cls]));
  const outer = enclosingOpeners(source.opener, open)
    .map((at) => byOpen.get(at))
    .find((cls) => cls !== undefined);
  return outer === undefined ? '' : `${outer.qualified}.`;
}

function bodyOpenAt(source: SourceFile, index: number): number {
  const { tokens } = source;
  const declares =
    TYPE_KEYWORDS.has(textAt(tokens, index)) &&
    tokens[index + 1]?.kind === 'identifier' &&
    textAt(tokens, index - 1) !== '.';
  return declares ? classBody(source, index) : -1;
}

type ClassPlace = {
  readonly index: number;
  readonly open: number;
  readonly outer: string;
  readonly pkg: string;
};

function classAt(source: SourceFile, { index, open, outer, pkg }: ClassPlace): ClassInfo {
  const { tokens } = source;
  const name = textAt(tokens, index + 1);
  const derived = tokens
    .slice(index + 2, open)
    .some(({ text }) => text === 'extends' || text === 'implements');
  const prefix = outer === '' && pkg !== '' ? `${pkg}.` : outer;
  return {
    name,
    qualified: `${prefix}${name}`,
    nested: outer !== '',
    open,
    derived,
    methods: methodsOf(source, open),
    fields: fieldsOf(source, open),
  };
}

export function classesOf(source: SourceFile, pkg: string): ClassInfo[] {
  const found: ClassInfo[] = [];
  for (const index of source.tokens.keys()) {
    const open = bodyOpenAt(source, index);
    if (open >= 0) {
      const outer = enclosingName(source, found, open);
      found.push(classAt(source, { index, open, outer, pkg }));
    }
  }
  return found;
}
