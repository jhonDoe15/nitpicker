import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';
import { ASSERTION_FORMS, unwrapOf } from '../../typed/syntax-views.mts';

export type Sink = { readonly value: TSESTree.Node };

const ANCHOR_ELEMENTS = new Set(['a', 'area']);
const EMBED_ELEMENTS = new Set(['iframe', 'embed', 'object', 'frame']);
const FORM_ELEMENTS = new Set(['form', 'button', 'input']);
const LINK_COMPONENT = /(?:Link|Anchor)$/u;
const NAVIGATION_METHODS = new Set(['assign', 'replace']);

function elementName(node: TSESTree.JSXOpeningElement): string {
  return node.name.type === AST_NODE_TYPES.JSXIdentifier ? node.name.name : '';
}

function isLocation(node: TSESTree.Node): boolean {
  const value = unwrapOf(node, ASSERTION_FORMS);
  if (value.type === AST_NODE_TYPES.Identifier) {
    return value.name === 'location';
  }
  return (
    value.type === AST_NODE_TYPES.MemberExpression &&
    !value.computed &&
    nameOf(value.property) === 'location' &&
    nameOf(value.object) === 'window'
  );
}

function isUrlAttribute(name: string, tag: string): boolean {
  return (
    (name === 'href' && (ANCHOR_ELEMENTS.has(tag) || LINK_COMPONENT.test(tag))) ||
    (name === 'src' && EMBED_ELEMENTS.has(tag)) ||
    ((name === 'action' || name === 'formAction') && FORM_ELEMENTS.has(tag))
  );
}

function embeddedValue(node: TSESTree.JSXAttribute): TSESTree.Expression | undefined {
  return node.value?.type === AST_NODE_TYPES.JSXExpressionContainer &&
    node.value.expression.type !== AST_NODE_TYPES.JSXEmptyExpression
    ? node.value.expression
    : undefined;
}

export function attributeSink(node: TSESTree.JSXAttribute): Sink | undefined {
  const name = node.name.type === AST_NODE_TYPES.JSXIdentifier ? node.name.name : '';
  const value = embeddedValue(node);
  return value !== undefined && isUrlAttribute(name, elementName(node.parent))
    ? { value }
    : undefined;
}

function leavesPage(callee: TSESTree.MemberExpression): boolean {
  const method = String(nameOf(callee.property));
  const opensWindow =
    method === 'open' && !isLocation(callee.object) && nameOf(callee.object) === 'window';
  return opensWindow || (NAVIGATION_METHODS.has(method) && isLocation(callee.object));
}

export function callSink(node: TSESTree.CallExpression): Sink | undefined {
  const { callee } = node;
  const [argument] = node.arguments;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    argument === undefined ||
    argument.type === AST_NODE_TYPES.SpreadElement
  ) {
    return undefined;
  }
  return leavesPage(callee) ? { value: argument } : undefined;
}

export function assignmentSink(node: TSESTree.AssignmentExpression): Sink | undefined {
  const { left } = node;
  const toHref =
    left.type === AST_NODE_TYPES.MemberExpression &&
    !left.computed &&
    nameOf(left.property) === 'href' &&
    isLocation(left.object);
  return node.operator === '=' && (toHref || isLocation(left)) ? { value: node.right } : undefined;
}
