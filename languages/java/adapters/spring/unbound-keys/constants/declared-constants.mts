import { blankLiterals } from '../../../review-rules/java-sources.mts';
import { closingIndex } from '../classes/source-structure.mts';
import type { EvaluatedKey } from '../../typed/unbound-types.mts';

const TERM = String.raw`(?:"[^"\\$\n]*"|[A-Za-z_][\w.]*)`;
const VALUE = String.raw`(${TERM}(?:\s*\+\s*${TERM})*)(?=[ \t]*(?:[;})]|\r?\n(?!\s*\+)|\r|$))`;
const CONSTANT_DECLARATION = new RegExp(
  String.raw`\b(?:static\s+final\s+String|const\s+val)\s+([A-Z][A-Z\d_]*)\s*` +
    String.raw`(?::\s*String\s*)?=\s*${VALUE}`,
  'gu',
);
const INTERFACE_HEAD = /(?<![\w.])interface\s+\w+[^;{()]*\{/gu;
const INTERFACE_FIELD = new RegExp(
  String.raw`(?<![\w.]\s*)\bString\s+([A-Z][A-Z\d_]*)\s*=\s*${VALUE}`,
  'gu',
);
const TERNARY = /^[^?]+\?([^?:]+):([^?:]+)$/u;
const RESOLUTION_PASSES = 3;

type Declaration = readonly [name: string, value: string];

export function evaluated(
  expression: string,
  constants: ReadonlyMap<string, string>,
): EvaluatedKey {
  let value = '';
  for (const token of expression.split('+').map((part) => part.trim())) {
    const resolved =
      /^"([^"]*)"$/u.exec(token)?.[1] ?? constants.get(token.slice(token.lastIndexOf('.') + 1));
    if (resolved === undefined) {
      return { value, complete: false };
    }
    value += resolved;
  }
  return { value, complete: true };
}

export function alternatives(
  expression: string,
  constants: ReadonlyMap<string, string>,
): EvaluatedKey[] {
  const branches = TERNARY.exec(expression);
  return (branches === null ? [expression] : branches.slice(1)).map((branch) =>
    evaluated(branch, constants),
  );
}

function interfaceBodies(text: string): string[] {
  const code = blankLiterals(text);
  return [...code.matchAll(INTERFACE_HEAD)].map((match) => {
    const open = match.index + match[0].length - 1;
    return text.slice(open + 1, closingIndex(code, open));
  });
}

function declarationsIn(text: string): Declaration[] {
  return [
    ...text.matchAll(CONSTANT_DECLARATION),
    ...interfaceBodies(text).flatMap((body) => [...body.matchAll(INTERFACE_FIELD)]),
  ].map(([, name = '', expression = '']) => [name, expression]);
}

function uniqueValues(
  declarations: readonly Declaration[],
  known: ReadonlyMap<string, string>,
): Map<string, string> {
  const values = new Map<string, Set<string>>();
  for (const [name, expression] of declarations) {
    const { value, complete } = evaluated(expression, known);
    if (complete) {
      values.set(name, (values.get(name) ?? new Set<string>()).add(value));
    }
  }
  const unique = new Map<string, string>();
  for (const [name, found] of values) {
    const [only, ...rest] = found;
    if (only !== undefined && rest.length === 0) {
      unique.set(name, only);
    }
  }
  return unique;
}

export function declaredIn(
  texts: readonly string[],
  inherited: ReadonlyMap<string, string> = new Map(),
): Map<string, string> {
  const declarations = texts.flatMap(declarationsIn);
  let resolved = uniqueValues(declarations, inherited);
  for (let pass = 1; pass < RESOLUTION_PASSES; pass += 1) {
    resolved = uniqueValues(declarations, new Map([...inherited, ...resolved]));
  }
  return resolved;
}
