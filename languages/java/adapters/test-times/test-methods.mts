import { escapeRegExp as escapedText } from '../../../../shared/paths/glob.mts';
import {
  closingBrace,
  outermostClasses,
  topLevelClasses,
  type Scope,
} from './sources/class-ranges.mts';

const escapeRegExp: (value: string) => string = escapedText;

const CALL = /^(.+?)\((?:[^()]|\([^()]*\))*\)(?:\[\d+\])?$/u;
const INDEXED = /^([\p{L}_$][\p{L}\p{N}_$]*)\[\d+\]$/u;
const DECLARED_NAME = String.raw`(\x60[^\x60]+\x60|"[^"\n]+"|'[^'\n]+'|[\p{L}_$][\p{L}\p{N}_$]*)`;
const NAME_QUOTES = /^[\x60"']|[\x60"']$/gu;
const DYNAMIC_TYPE_FORMS = String.raw`[\w.]+\s*<[^;{}()]*Dynamic\w*\s*>|Dynamic\w*(?:\[\])?`;
const DECLARATION = new RegExp(
  String.raw`(?:\b(?:void|fun|def)|${DYNAMIC_TYPE_FORMS})\s+${DECLARED_NAME}\s*\(`,
  'gu',
);
const TEMPLATE_ANNOTATION = /@(?:ParameterizedTest|RepeatedTest|TestFactory|TestTemplate)\b/gu;
const ANNOTATION_LINE = /^\s*@/u;
const SPOCK_DECLARATION = /^def\s/u;
const ITERATION_SUFFIX = / \[[^\]]*#\d+\]$/u;
const PLACEHOLDER = /#[\p{L}_$][\p{L}\p{N}_$.]*(?:\(\))?/u;
const WHERE_BLOCK = /^where:/mu;

type Declaration = { readonly name: string; readonly index: number; readonly spock: boolean };
type MethodBlock = { readonly line: number; readonly text: string };

function quoted(text: string): string {
  return JSON.stringify(text).slice(1, -1);
}

export function outerClassName(className: string): string {
  return String(String(className.split('.').at(-1)).split('$')[0]);
}

function scopeOf(text: string, className: string | undefined): Scope | undefined {
  const names = (className?.split('.').at(-1) ?? '').split('$');
  let scope: Scope = { start: 0, end: text.length, classBody: false };
  for (const [index, name] of names.entries()) {
    const body = outermostClasses(text, scope).find((range) => range.name === name);
    if (body === undefined && index > 0) {
      return undefined;
    }
    scope =
      body === undefined
        ? scope
        : { start: Math.min(body.start + 1, body.end), end: body.end, classBody: true };
  }
  return scope;
}

function declarations(text: string, scope: Scope): Declaration[] {
  const nested = scope.classBody ? outermostClasses(text, scope) : [];
  return [...text.slice(scope.start, scope.end).matchAll(DECLARATION)]
    .map((match) => ({
      name: String(match[1]).replace(NAME_QUOTES, ''),
      index: scope.start + match.index,
      spock: SPOCK_DECLARATION.test(match[0]),
    }))
    .filter(({ index }) => !nested.some((range) => range.start < index && index < range.end));
}

function namedByDisplayName(
  text: string,
  { name, scope, found }: { name: string; scope: Scope; found: readonly Declaration[] },
): Declaration | undefined {
  const annotation = text.indexOf(`@DisplayName("${quoted(name)}")`, scope.start);
  return annotation < 0 || annotation > scope.end
    ? undefined
    : found.find((declaration) => declaration.index > annotation);
}

function unrolledFrom(declaration: Declaration, testName: string): boolean {
  if (!declaration.spock) {
    return false;
  }
  const pattern = declaration.name.split(PLACEHOLDER).map(escapeRegExp).join('.*');
  return new RegExp(`^${pattern}$`, 'u').test(testName.replace(ITERATION_SUFFIX, ''));
}

function declarationBlock(
  text: string,
  declaration: { readonly index: number },
  end = closingBrace(text, declaration.index),
): MethodBlock {
  const lines = text.slice(0, declaration.index).split('\n');
  const declarationLine = lines.length;
  const annotations = lines.slice(0, -1).reverse();
  const firstAnnotation = annotations.findIndex((line) => !ANNOTATION_LINE.test(line));
  const above = firstAnnotation < 0 ? annotations.length : firstAnnotation;
  const start = text
    .split('\n')
    .slice(0, declarationLine - 1 - above)
    .join('\n').length;
  return {
    line: declarationLine,
    text: text
      .slice(start, end + 1)
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
      .join('\n'),
  };
}

export function testMethod(
  text: string,
  testName: string,
  className?: string,
): MethodBlock | undefined {
  const scope = scopeOf(text, className);
  if (scope === undefined) {
    return undefined;
  }
  const found = declarations(text, scope);
  const candidates = [CALL.exec(testName)?.[1], INDEXED.exec(testName)?.[1], testName];
  const declaration =
    found.find((entry) => candidates.includes(entry.name)) ??
    found.find((entry) => unrolledFrom(entry, testName)) ??
    namedByDisplayName(text, { name: testName, scope, found });
  return declaration === undefined ? undefined : declarationBlock(text, declaration);
}

export function classBlock(text: string, className: string): string | undefined {
  const name = outerClassName(className);
  const found = topLevelClasses(text).find((range) => range.name === name);
  return found === undefined
    ? undefined
    : declarationBlock(text, { index: found.declared }, found.end).text;
}

export function templateMethods(text: string, className?: string): string {
  const scope = scopeOf(text, className) ?? { start: 0, end: text.length, classBody: false };
  const found = declarations(text, scope);
  const annotated = [...text.slice(scope.start, scope.end).matchAll(TEMPLATE_ANNOTATION)]
    .map((match) => found.find((declaration) => declaration.index > scope.start + match.index))
    .filter((declaration) => declaration !== undefined)
    .map((declaration) => declarationBlock(text, declaration).text);
  const dataDriven = found
    .filter((declaration) => declaration.spock)
    .map((declaration) => declarationBlock(text, declaration).text)
    .filter((block) => WHERE_BLOCK.test(block));
  return [...annotated, ...dataDriven].join('\n');
}
