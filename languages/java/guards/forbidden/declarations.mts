import { escapeRegExp as untypedEscape } from '../../../../shared/paths/glob.mts';
import { lineAt } from '../../../../shared/conventions/lines.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import type { DeclaredUse, ForbiddenUse, TextOf } from './forbidden-types.mts';
import {
  closing,
  declaringBody,
  descriptorTypes,
  ownMember,
  parameterTypes,
} from './java-source.mts';
import { withoutAnnotations } from '../../source/frames/annotations.mts';
import { statementPrefix } from '../../fix/recipes/shared/spans.mts';
import { largest } from '../../../../shared/lists/lists.mts';

type Naming = RegExp;
type MethodOptions = { readonly naming: Naming; readonly constructor: boolean };
type Candidate = { readonly index: number; readonly types: string[] };

const escapeRegExp: (value: string) => string = untypedEscape;
const lineOfIndex: (text: string, index: number) => number = lineAt;

const FIELD_KINDS = new Set(['field', 'record component']);
const DECLARATION_END = /^(?:\{|;|throws\b|default\b)/;
const NOT_A_DECLARATION = /[=()]|\b(?:return|new|throw|record)\b/;

function simpleName(qualified: string): string {
  return textOf(qualified.split(/[.$]/).at(-1));
}

function methodCandidate(
  text: string,
  match: RegExpExecArray,
  { naming, constructor }: MethodOptions,
): Candidate | undefined {
  const prefix = statementPrefix(text, match.index);
  if (NOT_A_DECLARATION.test(prefix) || (!constructor && prefix.trim() === '')) {
    return undefined;
  }
  const open = match.index + match[0].length - 1;
  const close = closing(text, open);
  const parameters = close === -1 ? '' : text.slice(open + 1, close);
  const declared =
    close !== -1 &&
    DECLARATION_END.test(text.slice(close + 1).trimStart()) &&
    (naming.test(prefix) || naming.test(parameters));
  return declared ? { index: match.index, types: parameterTypes(parameters) } : undefined;
}

function typeScore(types: string[], descriptor: string[], constructor: boolean): number {
  const alignments = constructor
    ? [descriptor.slice(0, types.length), descriptor.slice(descriptor.length - types.length)]
    : [descriptor];
  return largest(
    alignments.map((aligned) => aligned.filter((type, at) => type === types[at]).length),
  );
}

function methodIndexes(
  text: string,
  { declaration: { member }, className }: DeclaredUse,
  naming: Naming,
): number[] {
  const name = textOf(member.split('(')[0]);
  const constructor = name === '<init>';
  const declared = constructor ? simpleName(className) : name;
  const descriptor = descriptorTypes(member);
  const inClass = ownMember(text, declaringBody(className, text));
  return [...text.matchAll(new RegExp(String.raw`(?<![\w$.])${escapeRegExp(declared)}\s*\(`, 'g'))]
    .filter((match) => inClass(match.index))
    .map((match) => methodCandidate(text, match, { naming, constructor }))
    .filter((candidate) => candidate !== undefined)
    .filter(({ types }) =>
      constructor ? types.length <= descriptor.length : types.length === descriptor.length,
    )
    .map((candidate) => ({
      ...candidate,
      score: typeScore(candidate.types, descriptor, constructor),
    }))
    .sort((left, right) => right.score - left.score || right.types.length - left.types.length)
    .map((candidate) => candidate.index);
}

function classIndexes(text: string, className: string, naming: Naming): number[] {
  const pattern = new RegExp(
    String.raw`\b(?:class|interface|enum|record)\s+${escapeRegExp(simpleName(className))}\b`,
    'g',
  );
  return [...text.matchAll(pattern)]
    .filter((match) => naming.test(textOf(text.slice(match.index).split('{')[0])))
    .map((match) => match.index);
}

function fieldIndexes(
  text: string,
  { declaration: { member }, className }: DeclaredUse,
  type: string,
): number[] {
  const pattern = new RegExp(
    String.raw`\b${escapeRegExp(type)}\b[\w\s<>[\],.?]*\b(${escapeRegExp(member)})\b(?!\s*\()`,
    'dg',
  );
  const inClass = ownMember(text, declaringBody(className, text));
  return [...text.matchAll(pattern)]
    .flatMap((match) => match.indices?.[1]?.slice(0, 1) ?? [])
    .filter((index) => inClass(index));
}

function declarationIndexes(use: DeclaredUse, text: string): number[] {
  const type = simpleName(use.signature);
  const naming = new RegExp(String.raw`\b${escapeRegExp(type)}\b`);
  const { kind } = use.declaration;
  if (kind === 'class') {
    return classIndexes(text, use.className, naming);
  }
  return kind === 'method' ? methodIndexes(text, use, naming) : fieldIndexes(text, use, type);
}

function ownClassIndex(className: string, text: string): number | undefined {
  return new RegExp(
    String.raw`\b(?:class|interface|enum|record)\s+${escapeRegExp(simpleName(className))}\b`,
  ).exec(text)?.index;
}

function classLine(className: string, text: string): number | undefined {
  const parts = className.split('$');
  const index = parts
    .map((_, dropped) => ownClassIndex(parts.slice(0, parts.length - dropped).join('$'), text))
    .find((found) => found !== undefined);
  return index === undefined ? undefined : lineOfIndex(text, index);
}

function isSynthetic(use: DeclaredUse): boolean {
  return (
    use.declaration.kind !== 'class' && textOf(use.declaration.member.split('(')[0]).includes('$')
  );
}

function accessorOf(use: DeclaredUse, field: DeclaredUse): boolean {
  const name = textOf(use.declaration.member.split('(')[0]);
  const fieldName = field.declaration.member;
  const capital = `${fieldName.charAt(0).toUpperCase()}${fieldName.slice(1)}`;
  return [
    '<init>',
    fieldName,
    `get${capital}`,
    `set${capital}`,
    `is${capital}`,
    `with${capital}`,
  ].includes(name);
}

function generatedFrom(use: DeclaredUse, field: DeclaredUse, text: string): boolean {
  if (use.className === field.className) {
    return accessorOf(use, field);
  }
  return (
    use.className.startsWith(`${field.className}$`) &&
    ownClassIndex(use.className, text) === undefined
  );
}

function coveredByField(
  use: DeclaredUse,
  placed: readonly ForbiddenUse[],
  text: string | undefined,
): boolean {
  const member = FIELD_KINDS.has(use.declaration.kind);
  return placed.some(
    (other) =>
      other.declaration !== undefined &&
      FIELD_KINDS.has(other.declaration.kind) &&
      (!member || other.line !== undefined || placed.indexOf(other) < placed.indexOf(use)) &&
      other.signature === use.signature &&
      generatedFrom(use, { ...other, declaration: other.declaration }, text ?? ''),
  );
}

function declarationPlacer(read: TextOf): (use: DeclaredUse) => ForbiddenUse {
  const texts = new Map<string, string | undefined>();
  const taken = new Set<string>();
  function textFor(file: string): string | undefined {
    if (!texts.has(file)) {
      const text = read(file);
      texts.set(file, text === undefined ? undefined : withoutAnnotations(text));
    }
    return texts.get(file);
  }
  return (use) => {
    const text = textFor(use.file);
    const indexes = text === undefined ? [] : declarationIndexes(use, text);
    const index = indexes.find((candidate) => !taken.has(`${use.file}\0${String(candidate)}`));
    taken.add(`${use.file}\0${String(index)}`);
    return index === undefined || text === undefined
      ? use
      : { ...use, line: lineOfIndex(text, index) };
  };
}

function isDeclared(use: ForbiddenUse): use is DeclaredUse {
  return use.declaration !== undefined;
}

export function placeDeclarations(uses: readonly ForbiddenUse[], read: TextOf): ForbiddenUse[] {
  const place = declarationPlacer(read);
  const placed = uses.flatMap((use) => {
    if (!isDeclared(use)) {
      return [use];
    }
    return isSynthetic(use) ? [] : [place(use)];
  });
  return placed.flatMap((use) => {
    if (!isDeclared(use) || use.line !== undefined) {
      return [use];
    }
    const text = read(use.file);
    if (use.declaration.kind !== 'class' && coveredByField(use, placed, text)) {
      return [];
    }
    const line = text === undefined ? undefined : classLine(use.className, text);
    return [line === undefined ? use : { ...use, line }];
  });
}
