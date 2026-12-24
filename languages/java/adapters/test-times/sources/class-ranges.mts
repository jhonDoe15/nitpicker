import { blankLiterals } from '../../review-rules/java-sources.mts';

export type Scope = { readonly start: number; readonly end: number; readonly classBody: boolean };
export type ClassRange = {
  readonly name: string | undefined;
  readonly declared: number;
  readonly start: number;
  readonly end: number;
};

const CLASS_DECLARATION =
  /(?<![.:\p{L}\p{N}_$])(?:class|interface|object|record)\s+(?:\x60([^\x60\n]+)\x60|([\p{L}_$][\p{L}\p{N}_$]*))/gu;
const NEXT_DECLARATION =
  /[;}]|^[ \t]*(?:@[\w.:]+[ \t]+)*(?:[a-z]+[ \t]+)*(?:class|interface|object|record|fun|val|var|typealias)\s/mu;
const ANNOTATION_LINE = /^\s*@[\w.:]+\s*$/u;
const BRACES_OUTSIDE_LITERALS = /"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|[{}]/gu;
const BRACE_DEPTH: Readonly<Record<string, number>> = { '{': 1, '}': -1 };

export function closingBrace(text: string, from: number): number {
  const open = text.indexOf('{', from);
  if (open < 0) {
    return text.length - 1;
  }
  let depth = 0;
  for (const token of text.slice(open).matchAll(BRACES_OUTSIDE_LITERALS)) {
    depth += BRACE_DEPTH[token[0]] ?? 0;
    if (depth === 0) {
      return open + token.index;
    }
  }
  return text.length - 1;
}

function blankArguments(header: string): string {
  let depth = 0;
  return header
    .split('')
    .map((character) => {
      depth += Number(character === '(');
      const kept = depth === 0;
      depth -= Number(character === ')');
      return kept ? character : ' ';
    })
    .join('');
}

function headerEnd(header: string): number | undefined {
  const next = NEXT_DECLARATION.exec(header);
  if (next === null) {
    return undefined;
  }
  const lines = header.slice(0, next.index).split('\n');
  const kept = lines.findLastIndex((line, index) => {
    return index < lines.length - 1 && !ANNOTATION_LINE.test(line);
  });
  return lines.length === 1 ? next.index : lines.slice(0, kept + 1).join('\n').length;
}

function bodyOf(code: string, afterName: number): { readonly start: number; readonly end: number } {
  const open = code.indexOf('{', afterName);
  const header = code.slice(afterName, open < 0 ? code.length : open);
  const next = headerEnd(blankArguments(header));
  if (open >= 0 && next === undefined) {
    return { start: open, end: closingBrace(code, open) };
  }
  const end = afterName + (next ?? header.length);
  return { start: end, end };
}

function classesIn(text: string, scope: Scope): ClassRange[] {
  const code = blankLiterals(text);
  return [...code.slice(scope.start, scope.end).matchAll(CLASS_DECLARATION)].map((match) => {
    const declared = scope.start + match.index;
    const name = match[1] ?? match[2];
    return { name, declared, ...bodyOf(code, declared + match[0].length) };
  });
}

export function outermostClasses(text: string, scope: Scope): ClassRange[] {
  const classes = classesIn(text, scope);
  return classes.filter(
    (inner) =>
      !classes.some(
        (outer) => outer !== inner && outer.start < inner.start && inner.end <= outer.end,
      ),
  );
}

export function topLevelClasses(text: string): ClassRange[] {
  return outermostClasses(text, { start: 0, end: text.length, classBody: false });
}
