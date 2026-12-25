import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../../shared/traversal.mts';
import { definitionOf, isNullish, namedMember, type File } from '../file-view.mts';

const { DefinitionType } = TSESLint.Scope;

export function isErrorName(name: string | undefined): boolean {
  return name !== undefined && /^_*(?:e|er|ex)$|(?:err|error|exception|failure)$/iu.test(name);
}

export function namesError(file: File, value: TSESTree.Node): boolean {
  if (value.type === AST_NODE_TYPES.Identifier) {
    const isCaught = definitionOf(file, value)?.type === DefinitionType.CatchClause;
    return isCaught || isErrorName(value.name);
  }
  return isErrorName(namedMember(value));
}

function isFilled(value: TSESTree.Node): boolean {
  if (value.type === AST_NODE_TYPES.ArrayExpression) {
    return value.elements.length > 0;
  }
  const isFalse = value.type === AST_NODE_TYPES.Literal && value.value === false;
  return !(isFalse || isNullish(value));
}

function describesError(property: TSESTree.ObjectLiteralElement): boolean {
  if (property.type !== AST_NODE_TYPES.Property) {
    return false;
  }
  const { key, value } = property;
  const name = String(key.type === AST_NODE_TYPES.Literal ? key.value : nameOf(key));
  return (name === 'err' || /error/iu.test(name)) && isFilled(value);
}

export function isError(file: File, value: TSESTree.Node): boolean {
  if (value.type === AST_NODE_TYPES.ObjectExpression) {
    return value.properties.some((property) => describesError(property));
  }
  if (value.type === AST_NODE_TYPES.CallExpression) {
    return isErrorName(namedMember(value.callee) ?? nameOf(value.callee));
  }
  return value.type === AST_NODE_TYPES.NewExpression || namesError(file, value);
}

function addedPart(node: TSESTree.Node): readonly TSESTree.Node[] {
  return node.type === AST_NODE_TYPES.BinaryExpression && node.operator === '+'
    ? [node.left, node.right]
    : [];
}

export function isPlain(value: TSESTree.Node): boolean {
  return [...depthFirst(value, addedPart)].some(
    (part) =>
      part.type === AST_NODE_TYPES.Literal ||
      part.type === AST_NODE_TYPES.TemplateLiteral ||
      isNullish(part),
  );
}
