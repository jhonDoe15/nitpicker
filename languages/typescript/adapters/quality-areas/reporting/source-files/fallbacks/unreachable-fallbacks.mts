import type TypeScript from 'typescript';
import { childrenOf, typescriptApi } from '../../../../typed/typescript-program.mts';
import { chainEnd, depthFirst } from '../../../../../../../shared/traversal.mts';
import type { BranchMapEntry, FileCoverage, Span } from '../../../typed/reporting.mts';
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

function argumentRegex(
  constants: ConstantReader,
  call: MethodCall | undefined,
  method: 'match' | 'matchAll',
): Regex | undefined {
  const isCalled = call?.method === method && call.argument !== undefined;
  const regex = isCalled ? regexOf(constants.valueOf(call.argument)) : undefined;
  return regex?.flags.includes('g') === (method === 'matchAll') ? regex : undefined;
}

function matchedRegex(constants: ConstantReader, node: TypeScript.Expression): Regex | undefined {
  const repeated = constants.iterated(node);
  if (repeated !== undefined) {
    return argumentRegex(constants, methodCall(repeated), 'matchAll');
  }
  const call = methodCall(constants.valueOf(node));
  return call?.method === 'exec'
    ? regexOf(constants.valueOf(call.receiver))
    : argumentRegex(constants, call, 'match');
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

function hasNamedGroup(
  constants: ConstantReader,
  holder: TypeScript.Expression,
  name: string,
): boolean {
  return (
    ts.isPropertyAccessExpression(holder) &&
    holder.name.text === 'groups' &&
    constants.isOnlyRead(holder.expression) &&
    groupsOf(constants, holder.expression).has(name)
  );
}

function hasElement(constants: ConstantReader, list: TypeScript.Expression, at: number): boolean {
  return groupsOf(constants, list).has(at) || (at === 0 && alwaysHasFirstPart(constants, list));
}

function isAlwaysPresent(constants: ConstantReader, node: TypeScript.Expression): boolean {
  if (!(ts.isElementAccessExpression(node) || ts.isPropertyAccessExpression(node))) {
    return false;
  }
  const key = accessedKey(node);
  const holder = constants.valueOf(node.expression);
  if (ts.isOptionalChain(holder) || !constants.isOnlyRead(node.expression)) {
    return false;
  }
  return typeof key === 'number'
    ? !ts.isOptionalChain(node) && hasElement(constants, node.expression, key)
    : key !== undefined && hasNamedGroup(constants, holder, key);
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

export function unreachableStarts(source: string, file: string): ReadonlySet<string> {
  if (!source.includes('??')) {
    return new Set();
  }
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

type MissedBranch = {
  readonly id: string;
  readonly branch: BranchMapEntry;
  readonly hits: readonly number[];
};

function missedChoices({ b: hits = {}, branchMap = {} }: FileCoverage): MissedBranch[] {
  return Object.entries(branchMap)
    .filter(([, { type }]) => type === 'binary-expr')
    .map(([id, branch]) => ({ id, branch, hits: hits[id] ?? [] }))
    .filter((missed) => missed.hits.includes(0));
}

function reachableArms(missed: MissedBranch, unreachable: ReadonlySet<string>): MissedBranch {
  const { id, branch, hits } = missed;
  const { locations = [] } = branch;
  function isReachable(index: number): boolean {
    return index === 0 || hits[index] !== 0 || !unreachable.has(startOf(locations[index]));
  }
  return {
    id,
    hits: hits.filter((_, index) => isReachable(index)),
    branch: { ...branch, locations: locations.filter((_, index) => isReachable(index)) },
  };
}

export function withoutUnreachableFallbacks(
  coverage: FileCoverage,
  source: string,
  file: string,
): FileCoverage {
  const missed = missedChoices(coverage);
  if (missed.length === 0) {
    return coverage;
  }
  const unreachable = unreachableStarts(source, file);
  const counted = missed.map((branch) => reachableArms(branch, unreachable));
  return {
    ...coverage,
    b: { ...coverage.b, ...Object.fromEntries(counted.map(({ id, hits }) => [id, hits])) },
    branchMap: {
      ...coverage.branchMap,
      ...Object.fromEntries(counted.map(({ id, branch }) => [id, branch])),
    },
  };
}
