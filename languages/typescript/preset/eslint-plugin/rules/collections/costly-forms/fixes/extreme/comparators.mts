import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../../shared/traversal.mts';
import { variableNamed } from '../../../../analysis/ancestry/ancestry.mts';
import { operandsOf, soleReturnedValue } from '../../../../typed/syntax-views.mts';
import { memberName, someNode, unwrapped } from '../../repeated-runs.mts';

export type Comparator = {
  readonly candidate: string;
  readonly best: string;
  readonly less: string;
};

type Parameters = readonly [string, string];

const NUMERIC_READS = new Set(['getTime', 'valueOf']);

type Step = { readonly text: string; readonly next: TSESTree.Node };

function memberStep(member: TSESTree.MemberExpression): Step | undefined {
  const name = member.optional || member.computed ? undefined : memberName(member);
  return name === undefined ? undefined : { text: `.${name}`, next: unwrapped(member.object) };
}

function plainMethodCall(node: TSESTree.Node): TSESTree.MemberExpression | undefined {
  const callee =
    node.type === AST_NODE_TYPES.CallExpression && !node.optional
      ? unwrapped(node.callee)
      : undefined;
  return callee?.type === AST_NODE_TYPES.MemberExpression && !callee.optional ? callee : undefined;
}

function numericRead(call: TSESTree.Node): Step | undefined {
  const callee = plainMethodCall(call);
  const name = callee && memberName(callee);
  return call.type === AST_NODE_TYPES.CallExpression &&
    call.arguments.length === 0 &&
    callee !== undefined &&
    name !== undefined &&
    NUMERIC_READS.has(name)
    ? { text: `.${name}()`, next: unwrapped(callee.object) }
    : undefined;
}

function stepOf(current: TSESTree.Node, outermost: boolean): Step | undefined {
  if (current.type === AST_NODE_TYPES.MemberExpression) {
    return memberStep(current);
  }
  return outermost ? numericRead(current) : undefined;
}

function pathKey(node: TSESTree.Node, parameter: string): string | undefined {
  const start = unwrapped(node);
  const steps: Step[] = [];
  const chain = chainOf<TSESTree.Node>(start, (current) => {
    if (current.type === AST_NODE_TYPES.Identifier) {
      return undefined;
    }
    const step = stepOf(current, steps.length === 0);
    if (step === undefined) {
      return undefined;
    }
    steps.push(step);
    return step.next;
  });
  const root = chain.at(-1);
  return root?.type === AST_NODE_TYPES.Identifier && root.name === parameter
    ? steps
        .map(({ text }) => text)
        .reverse()
        .join('')
    : undefined;
}

function mirrored(left: TSESTree.Node, right: TSESTree.Node, [first, second]: Parameters): boolean {
  const forward = [pathKey(left, first), pathKey(right, second)];
  const backward = [pathKey(left, second), pathKey(right, first)];
  return [forward, backward].some(
    ([one, other]) => one !== undefined && other !== undefined && one === other,
  );
}

function isLocaleOrder(node: TSESTree.Node, parameters: Parameters): boolean {
  const callee = plainMethodCall(node);
  const [argument, ...extra] = node.type === AST_NODE_TYPES.CallExpression ? node.arguments : [];
  return (
    callee !== undefined &&
    memberName(callee) === 'localeCompare' &&
    extra.length === 0 &&
    argument !== undefined &&
    argument.type !== AST_NODE_TYPES.SpreadElement &&
    mirrored(callee.object, argument, parameters)
  );
}

function isOrderTerm(term: TSESTree.Node, parameters: Parameters): boolean {
  const current = unwrapped(term);
  return current.type === AST_NODE_TYPES.BinaryExpression && current.operator === '-'
    ? mirrored(current.left, current.right, parameters)
    : isLocaleOrder(current, parameters);
}

function parametersOf(
  fn: TSESTree.ArrowFunctionExpression | TSESTree.FunctionDeclaration,
): Parameters | undefined {
  const [first, second] = fn.params;
  return fn.params.length === 2 &&
    !fn.async &&
    first?.type === AST_NODE_TYPES.Identifier &&
    second?.type === AST_NODE_TYPES.Identifier &&
    first.name !== second.name
    ? [first.name, second.name]
    : undefined;
}

function usesThis(fn: TSESTree.Node): boolean {
  return someNode(fn, (node) => node.type === AST_NODE_TYPES.ThisExpression);
}

function orderOf(
  sourceCode: SourceCode,
  fn: TSESTree.ArrowFunctionExpression | TSESTree.FunctionDeclaration,
): Comparator | undefined {
  const parameters = parametersOf(fn);
  const body = soleReturnedValue(fn);
  if (parameters === undefined || body === undefined || usesThis(fn)) {
    return undefined;
  }
  const terms = operandsOf(unwrapped(body), '||');
  if (!terms.every((term) => isOrderTerm(term, parameters))) {
    return undefined;
  }
  const text = sourceCode.getText(body);
  const grouped = terms.length > 1 ? `(${text})` : text;
  return { candidate: parameters[0], best: parameters[1], less: `${grouped} < 0` };
}

type Ordered = TSESTree.ArrowFunctionExpression | TSESTree.FunctionDeclaration;

function namedDeclaration(node: TSESTree.Node | undefined): Ordered | undefined {
  return node?.type === AST_NODE_TYPES.FunctionDeclaration && !node.generator ? node : undefined;
}

function constantArrow(definition: TSESLint.Scope.Definition | undefined): Ordered | undefined {
  return definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.parent.kind === 'const' &&
    definition.node.init?.type === AST_NODE_TYPES.ArrowFunctionExpression
    ? definition.node.init
    : undefined;
}

function declaredFunction(
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
): Ordered | undefined {
  const definition = variableNamed(sourceCode, identifier)?.defs[0];
  return definition?.type === TSESLint.Scope.DefinitionType.FunctionName
    ? namedDeclaration(definition.node)
    : constantArrow(definition);
}

export function inlineComparator(
  sourceCode: SourceCode,
  node: TSESTree.Node,
): Comparator | undefined {
  return node.type === AST_NODE_TYPES.ArrowFunctionExpression
    ? orderOf(sourceCode, node)
    : undefined;
}

export function referencedComparator(
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
): Comparator | undefined {
  const fn = declaredFunction(sourceCode, identifier);
  const parameters = fn === undefined ? undefined : parametersOf(fn);
  if (fn === undefined || parameters === undefined || orderOf(sourceCode, fn) === undefined) {
    return undefined;
  }
  const candidate = identifier.name === 'candidate' ? 'next' : 'candidate';
  const best = identifier.name === 'best' ? 'top' : 'best';
  return { candidate, best, less: `${identifier.name}(${candidate}, ${best}) < 0` };
}
