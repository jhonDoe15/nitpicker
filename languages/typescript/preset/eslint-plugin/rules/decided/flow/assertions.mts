import {
  AST_NODE_TYPES,
  TSESLint,
  type ParserServicesWithTypeInformation,
  type TSESTree,
} from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { toTerm } from '../../analysis/logic/estree-terms.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { term } from '../../../../../../../shared/logic/terms.mts';
import { scopeChain } from '../../analysis/ancestry/ancestry.mts';
import { ts } from '../../typed/typescript-views.mts';
import type { FlowContext } from '../effects.mts';
import { fact, factOfTerm, type Fact } from '../facts.mts';

type Scope = Pick<FlowContext, 'sourceCode' | 'services'>;

const { DefinitionType } = TSESLint.Scope;
const ASSERT_MODULES = new Set(['assert', 'node:assert', 'assert/strict', 'node:assert/strict']);
const CONDITION_METHODS = new Set(['ok']);

function importedFrom(identifier: TSESTree.Identifier, sourceCode: SourceCode): string | undefined {
  const variable = scopeChain(sourceCode.getScope(identifier))
    .find((scope) => scope.set.has(identifier.name))
    ?.set.get(identifier.name);
  const [definition] = variable?.defs ?? [];
  return definition?.type === DefinitionType.ImportBinding &&
    definition.parent.type === AST_NODE_TYPES.ImportDeclaration
    ? definition.parent.source.value
    : undefined;
}

function isLibraryAssert(
  callee: TSESTree.CallExpression['callee'],
  sourceCode: SourceCode,
): boolean {
  const owner = callee.type === AST_NODE_TYPES.MemberExpression ? callee.object : callee;
  if (owner.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const source = importedFrom(owner, sourceCode);
  return source !== undefined && ASSERT_MODULES.has(source);
}

function isNumberLiteral(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.Literal && !('regex' in node) && !Number.isNaN(node.value);
}

function throwsUnless(line: string, text: string): string {
  return `line ${line} throws unless \`${text}\``;
}

function equalityFact(
  [left, right]: readonly [TSESTree.Node, TSESTree.Node],
  sourceCode: SourceCode,
  line: string,
): Fact {
  const equality = term('binary', '===', [toTerm(left, sourceCode), toTerm(right, sourceCode)]);
  const text = `${sourceCode.getText(left)} === ${sourceCode.getText(right)}`;
  return factOfTerm(equality, { holds: true, reason: throwsUnless(line, text) });
}

function methodOf(callee: TSESTree.CallExpression['callee']): string | undefined {
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.property.type === AST_NODE_TYPES.Identifier
    ? callee.property.name
    : undefined;
}

function strictEqualFact(
  call: TSESTree.CallExpression,
  sourceCode: SourceCode,
  line: string,
): Fact | undefined {
  const [left, right] = call.arguments;
  const isTested =
    left !== undefined && right !== undefined && (isNumberLiteral(left) || isNumberLiteral(right));
  return isTested ? equalityFact([left, right], sourceCode, line) : undefined;
}

function libraryFact(
  call: TSESTree.CallExpression,
  sourceCode: SourceCode,
  line: string,
): Fact | undefined {
  const { callee } = call;
  const [condition] = call.arguments;
  if (condition === undefined || !isLibraryAssert(callee, sourceCode)) {
    return undefined;
  }
  const method = methodOf(callee);
  if (method === undefined || CONDITION_METHODS.has(method)) {
    const reason = throwsUnless(line, sourceCode.getText(condition));
    return fact(condition, sourceCode, { holds: true, reason });
  }
  return method === 'strictEqual' ? strictEqualFact(call, sourceCode, line) : undefined;
}

function assertedParameter(predicate: TypeScript.TypePredicate | undefined): number | undefined {
  return predicate?.kind === ts.TypePredicateKind.AssertsIdentifier && predicate.type === undefined
    ? predicate.parameterIndex
    : undefined;
}

function assertedArgument(
  call: TSESTree.CallExpression,
  services: ParserServicesWithTypeInformation,
): TSESTree.CallExpressionArgument | undefined {
  const checker = services.program.getTypeChecker();
  const signature = checker.getResolvedSignature(services.esTreeNodeToTSNodeMap.get(call));
  const file = signature?.declaration?.getSourceFile();
  if (
    signature === undefined ||
    file === undefined ||
    file.isDeclarationFile ||
    file.fileName.includes('node_modules')
  ) {
    return undefined;
  }
  const index = assertedParameter(checker.getTypePredicateOfSignature(signature));
  return index === undefined ? undefined : call.arguments[index];
}

function projectFact(
  call: TSESTree.CallExpression,
  { sourceCode, services }: Scope,
  line: string,
): Fact | undefined {
  const argument = assertedArgument(call, services);
  if (argument === undefined) {
    return undefined;
  }
  return fact(argument, sourceCode, {
    holds: true,
    reason: throwsUnless(line, sourceCode.getText(argument)),
  });
}

/**
 * What a call statement to `node:assert` (`assert(c)`, `assert.ok(c)`, `assert.strictEqual(x,
 * literal)`) or to a project function with an `asserts c` signature guarantees after it.
 */
export function assertionFacts(node: TSESTree.Statement, flow: Scope): Fact[] {
  const call = node.type === AST_NODE_TYPES.ExpressionStatement ? node.expression : undefined;
  if (call?.type !== AST_NODE_TYPES.CallExpression || call.optional) {
    return [];
  }
  const line = String(node.loc.start.line);
  const known = libraryFact(call, flow.sourceCode, line) ?? projectFact(call, flow, line);
  return known === undefined ? [] : [known];
}
