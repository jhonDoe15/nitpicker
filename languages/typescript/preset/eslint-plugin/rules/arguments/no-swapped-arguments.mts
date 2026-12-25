import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { typedScopeOf } from '../promises/cannot-reject.mts';
import { ts } from '../typed/typescript-views.mts';
import { findSwaps, type Parameter, type Swap } from './swapped-names.mts';
import { isFunctionNode } from '../analysis/constant-resolution.mts';
import { descendants } from '../recursion/graph/file-calls.mts';
import type { SourceCode } from '../typed/node-views.mts';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';
import { isProjectFile } from '../analysis/mutation/caller-objects.mts';

type Docs = { readonly requiresTypeChecking: boolean };
type MessageIds = 'swappedArguments';
type CallLike = TSESTree.CallExpression | TSESTree.NewExpression;

const COMPARING = new Set(['===', '!==', '==', '!=', '<', '<=', '>', '>=']);

function argumentName(node: TSESTree.CallExpressionArgument): string | undefined {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return node.name;
  }
  return node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    node.object.type === AST_NODE_TYPES.ThisExpression &&
    node.property.type === AST_NODE_TYPES.Identifier
    ? node.property.name
    : undefined;
}

function givenNames(call: CallLike): (string | undefined)[] {
  const names: (string | undefined)[] = [];
  for (const argument of call.arguments) {
    if (argument.type === AST_NODE_TYPES.SpreadElement) {
      break;
    }
    names.push(argumentName(argument));
  }
  return names;
}

function isTested(parent: TSESTree.Node, node: TSESTree.Node): boolean {
  return (
    (parent.type === AST_NODE_TYPES.IfStatement ||
      parent.type === AST_NODE_TYPES.ConditionalExpression ||
      parent.type === AST_NODE_TYPES.WhileStatement) &&
    parent.test === node
  );
}

function isOperand(parent: TSESTree.Node): boolean {
  return (
    parent.type === AST_NODE_TYPES.LogicalExpression ||
    (parent.type === AST_NODE_TYPES.UnaryExpression && parent.operator === '!') ||
    (parent.type === AST_NODE_TYPES.BinaryExpression && COMPARING.has(parent.operator))
  );
}

function isQuestion(node: TSESTree.Node): boolean {
  const { parent } = node;
  return parent !== undefined && (isOperand(parent) || isTested(parent, node));
}

function scopeAround(node: TSESTree.Node): TSESTree.Node | undefined {
  return ancestorsOf(node).find(isFunctionNode);
}

function isAskedBothWays(sourceCode: SourceCode, call: CallLike, { index, other }: Swap): boolean {
  if (!isQuestion(call)) {
    return false;
  }
  const given = givenNames(call);
  const callee = sourceCode.getText(call.callee);
  const around = scopeAround(call);
  return descendants(around ?? sourceCode.ast).some((node) => {
    if (node.type !== call.type || !isQuestion(node) || scopeAround(node) !== around) {
      return false;
    }
    const names = givenNames(node);
    return (
      sourceCode.getText(node.callee) === callee &&
      names[index] === given[other] &&
      names[other] === given[index]
    );
  });
}

function isProjectSource(program: TypeScript.Program, file: TypeScript.SourceFile): boolean {
  return !file.isDeclarationFile && isProjectFile(program, file);
}

type Callee = {
  readonly parameters: Parameter[];
  readonly declaration: TypeScript.SignatureDeclaration;
};

function parametersOf(declaration: TypeScript.SignatureDeclaration): Parameter[] {
  const parameters: Parameter[] = [];
  for (const parameter of declaration.parameters) {
    if (parameter.dotDotDotToken !== undefined || !ts.isIdentifier(parameter.name)) {
      break;
    }
    if (parameter.name.text !== 'this') {
      parameters.push({ name: parameter.name.text, type: parameter.type?.getText() ?? '' });
    }
  }
  return parameters;
}

function calleeOf(
  program: TypeScript.Program,
  signature: TypeScript.Signature | undefined,
): Callee | undefined {
  const declaration = signature?.declaration;
  if (
    declaration === undefined ||
    ts.isJSDocSignature(declaration) ||
    ts.isJSDocFunctionType(declaration) ||
    !isProjectSource(program, declaration.getSourceFile())
  ) {
    return undefined;
  }
  return { parameters: parametersOf(declaration), declaration };
}

export const rule: TSESLint.RuleModule<MessageIds, [], Docs> = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Disallow an argument named like a different parameter of the called function',
      requiresTypeChecking: true,
    },
    schema: [],
    messages: {
      swappedArguments:
        '`{{ passed }}` is passed as `{{ slot }}` and `{{ other }}` as `{{ otherSlot }}`; did you swap them? Pass the arguments in the order of the parameters.',
    },
  },
  create(context) {
    const scope = typedScopeOf(context);
    if (scope === undefined) {
      return {};
    }
    const { services } = scope;
    const checker = services.program.getTypeChecker();

    function check(call: CallLike): void {
      const given = givenNames(call);
      if (given.length < 2 || given.every((name) => name === undefined)) {
        return;
      }
      const tsCall = services.esTreeNodeToTSNodeMap.get(call);
      const signature = checker.getResolvedSignature(tsCall);
      const callee = calleeOf(services.program, signature);
      if (callee === undefined) {
        return;
      }
      const { parameters } = callee;
      const recursive = context.sourceCode
        .getAncestors(call)
        .some((ancestor) => services.esTreeNodeToTSNodeMap.get(ancestor) === callee.declaration);
      for (const swap of findSwaps(parameters, given, recursive)) {
        if (isAskedBothWays(context.sourceCode, call, swap)) {
          continue;
        }
        context.report({
          node: call,
          messageId: 'swappedArguments',
          data: swap.data,
        });
      }
    }

    return { CallExpression: check, NewExpression: check };
  },
};
