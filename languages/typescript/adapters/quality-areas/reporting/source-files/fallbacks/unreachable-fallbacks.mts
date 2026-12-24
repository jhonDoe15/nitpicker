import type TypeScript from 'typescript';
import { childrenOf, typescriptApi } from '../../../../typed/typescript-program.mts';
import { chainEnd, depthFirst } from '../../../../../../../shared/traversal.mts';
import type { FileCoverage, Span } from '../../../typed/reporting.mts';
import { constantReader, type ConstantReader } from './source-constants.mts';
import { requiredGroups } from './required-groups.mts';

const ts = typescriptApi();
const NO_GROUPS: ReadonlySet<number | string> = new Set();

type Regex = { readonly pattern: string; readonly flags: string };

function regexOf(node: TypeScript.Expression | undefined): Regex | undefined {
  if (node === undefined || !ts.isRegularExpressionLiteral(node)) {
    return undefined;
  }
  const end = node.text.lastIndexOf('/');
  return { pattern: node.text.slice(1, end), flags: node.text.slice(end + 1) };
}

type MethodCall = {
  readonly receiver: TypeScript.Expression;
  readonly method: string;
  readonly argument: TypeScript.Expression | undefined;
};

function methodCall(node: TypeScript.Expression): MethodCall | undefined {
  if (!(ts.isCallExpression(node) && ts.isPropertyAccessExpression(node.expression))) {
    return undefined;
  }
  const [argument, ...others] = node.arguments;
  return others.length > 0
    ? undefined
    : { receiver: node.expression.expression, method: node.expression.name.text, argument };
}

function matchedRegex(constants: ConstantReader, node: TypeScript.Expression): Regex | undefined {
  const repeated = constants.iterated(node);
  const call = methodCall(repeated ?? constants.valueOf(node));
  if (call === undefined) {
    return undefined;
  }
  const { receiver, method, argument } = call;
  if (repeated === undefined && method === 'exec') {
    return regexOf(constants.valueOf(receiver));
  }
  const regex = argument && regexOf(constants.valueOf(argument));
  const isGlobal = regex?.flags.includes('g') === true;
  return method === (repeated === undefined ? 'match' : 'matchAll') &&
    isGlobal === (repeated !== undefined)
    ? regex
    : undefined;
}

function groupsOf(
  constants: ConstantReader,
  node: TypeScript.Expression,
): ReadonlySet<number | string> {
  const regex = matchedRegex(constants, node);
  return regex === undefined || regex.flags.includes('v')
    ? NO_GROUPS
    : requiredGroups(regex.pattern);
}

function alwaysHasFirstPart(constants: ConstantReader, node: TypeScript.Expression): boolean {
  const call = methodCall(constants.valueOf(node));
  const separator = call?.argument && constants.valueOf(call.argument);
  if (call?.method !== 'split' || separator === undefined) {
    return false;
  }
  const regex = regexOf(separator);
  return regex === undefined
    ? ts.isStringLiteralLike(separator) && separator.text !== ''
    : !new RegExp(regex.pattern, regex.flags).test('');
}

function accessedKey(
  node: TypeScript.ElementAccessExpression | TypeScript.PropertyAccessExpression,
): number | string | undefined {
  if (ts.isPropertyAccessExpression(node)) {
    return node.name.text;
  }
  const key = node.argumentExpression;
  if (ts.isNumericLiteral(key)) {
    return Number(key.text);
  }
  return ts.isStringLiteralLike(key) ? key.text : undefined;
}

function isAlwaysPresent(constants: ConstantReader, node: TypeScript.Expression): boolean {
  if (!(ts.isElementAccessExpression(node) || ts.isPropertyAccessExpression(node))) {
    return false;
  }
  const key = accessedKey(node);
  const holder = constants.valueOf(node.expression);
  if (key === undefined || ts.isOptionalChain(holder) || !constants.isOnlyRead(node.expression)) {
    return false;
  }
  if (typeof key === 'string') {
    return (
      ts.isPropertyAccessExpression(holder) &&
      holder.name.text === 'groups' &&
      constants.isOnlyRead(holder.expression) &&
      groupsOf(constants, holder.expression).has(key)
    );
  }
  return (
    !ts.isOptionalChain(node) &&
    (groupsOf(constants, node.expression).has(key) ||
      (key === 0 && alwaysHasFirstPart(constants, node.expression)))
  );
}

function isFallback(node: TypeScript.Node): node is TypeScript.BinaryExpression {
  return (
    ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken
  );
}

function firstChoice(
  { unwrapped }: ConstantReader,
  fallback: TypeScript.BinaryExpression,
): TypeScript.Expression {
  return chainEnd<TypeScript.Expression>(fallback, (node) =>
    isFallback(node) ? unwrapped(node.left) : undefined,
  );
}

function unreachableStarts(source: string, file: string): ReadonlySet<string> {
  const constants = constantReader(source, file);
  const { sourceFile } = constants;
  const fallbacks = [...depthFirst<TypeScript.Node>(sourceFile, childrenOf)]
    .filter(isFallback)
    .filter((node) => isAlwaysPresent(constants, firstChoice(constants, node)));
  return new Set(
    fallbacks.flatMap(({ right }) =>
      [right, constants.unwrapped(right)].map((node) => {
        const { line, character } = sourceFile.getLineAndCharacterOfPosition(
          node.getStart(sourceFile),
        );
        return `${String(line + 1)}:${String(character)}`;
      }),
    ),
  );
}

function startOf(span: Span | undefined): string {
  return `${String(span?.start?.line)}:${String(span?.start?.column)}`;
}

export function withoutUnreachableFallbacks(
  coverage: FileCoverage,
  source: string,
  file: string,
): FileCoverage {
  const { b: hits = {}, branchMap = {} } = coverage;
  const missed = Object.entries(branchMap).filter(
    ([id, { type }]) => type === 'binary-expr' && hits[id]?.includes(0) === true,
  );
  if (missed.length === 0 || !source.includes('??')) {
    return coverage;
  }
  const unreachable = unreachableStarts(source, file);
  const counted = missed.map(([id, branch]) => {
    const locations = branch.locations ?? [];
    const kept = (hits[id] ?? []).flatMap((count, index) =>
      count === 0 && index > 0 && unreachable.has(startOf(locations[index])) ? [] : [index],
    );
    return {
      id,
      hits: kept.map((index) => hits[id]?.[index] ?? 0),
      branch: { ...branch, locations: kept.flatMap((index) => locations[index] ?? []) },
    };
  });
  return {
    ...coverage,
    b: { ...hits, ...Object.fromEntries(counted.map((entry) => [entry.id, entry.hits])) },
    branchMap: {
      ...branchMap,
      ...Object.fromEntries(counted.map((entry) => [entry.id, entry.branch])),
    },
  };
}
