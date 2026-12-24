import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../analysis/constant-resolution.mts';
import { plainName } from '../encoding/plain-names.mts';
import { valueKind } from '../encoding/value-kinds.mts';
import { memberName, unwrapped, type Context } from '../security/security-values.mts';
import { LOWER_TO_UPPER_CASE } from '../../../../../../shared/patterns/text-patterns.mts';

const BYTE_WORDS = new Set(['byte', 'bytes']);
const MEASURES = new Set([
  'bytelength',
  'byteoffset',
  'bytesread',
  'byteswritten',
  'bytesreceived',
]);
const STRING_CALLS = new Set(['stringify', 'String', 'trim', 'toString', 'toLowerCase']);

function words(name: string): string[] {
  return name
    .replace(LOWER_TO_UPPER_CASE, '$1 $2')
    .split(/[\s_$-]+/u)
    .map((word) => word.toLowerCase());
}

function isByteName(name: string | undefined): boolean {
  return (
    name !== undefined &&
    !MEASURES.has(name.toLowerCase()) &&
    words(name).some((word) => BYTE_WORDS.has(word))
  );
}

export function leaves(node: TSESTree.Node): TSESTree.Node[] {
  const found: TSESTree.Node[] = [];
  const pending = [node];
  for (const current of pending) {
    const plain = unwrapped(current);
    if (
      plain.type === AST_NODE_TYPES.BinaryExpression &&
      ['+', '-', '*'].includes(plain.operator)
    ) {
      pending.push(plain.left, plain.right);
    } else {
      found.push(plain);
    }
  }
  return found;
}

export function hasByteName(node: TSESTree.Node): boolean {
  return leaves(node).some((leaf) => isByteName(plainName(leaf)));
}

function annotationOf(name: TSESTree.Node | undefined): TSESTree.TypeNode | undefined {
  return name?.type === AST_NODE_TYPES.Identifier ? name.typeAnnotation?.typeAnnotation : undefined;
}

function startsAsText(definition: TSESTree.Node | undefined): boolean {
  return (
    definition?.type === AST_NODE_TYPES.VariableDeclarator &&
    definition.init !== null &&
    isTextLiteral(definition.init)
  );
}

function annotatedAsString(context: Context, identifier: TSESTree.Identifier): boolean {
  const definition = findVariable(context, identifier, identifier.name)?.defs.at(0);
  const annotation = annotationOf(definition?.name);
  return annotation === undefined
    ? startsAsText(definition?.node)
    : annotation.type === AST_NODE_TYPES.TSStringKeyword;
}

function isTextLiteral(node: TSESTree.Node): boolean {
  const plain = unwrapped(node);
  return (
    plain.type === AST_NODE_TYPES.TemplateLiteral ||
    (plain.type === AST_NODE_TYPES.Literal && typeof plain.value === 'string')
  );
}

export function isText(context: Context, node: TSESTree.Node): boolean {
  const plain = unwrapped(node);
  const kind = valueKind(context, plain);
  if (kind !== 'unknown') {
    return kind !== 'number';
  }
  if (plain.type === AST_NODE_TYPES.Identifier) {
    return annotatedAsString(context, plain);
  }
  if (plain.type === AST_NODE_TYPES.CallExpression) {
    return STRING_CALLS.has(plainName(plain.callee) ?? '');
  }
  return isTextLiteral(plain);
}

function isTextLength(context: Context, node: TSESTree.Node): boolean {
  const plain = unwrapped(node);
  return (
    plain.type === AST_NODE_TYPES.MemberExpression &&
    memberName(plain) === 'length' &&
    isText(context, plain.object)
  );
}

export function hasTextLength(context: Context, node: TSESTree.Node): boolean {
  return leaves(node).some((leaf) => isTextLength(context, leaf));
}
