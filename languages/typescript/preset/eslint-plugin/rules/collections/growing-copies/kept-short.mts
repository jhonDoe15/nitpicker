import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import {
  allNodes,
  constDeclarator,
  memberName,
  numberValue,
  referencesName,
  unwrapped,
} from '../costly-forms/repeated-runs.mts';
import { isAssignmentTarget } from '../costly-forms/receivers/read-only-uses.mts';
import { readsElement } from '../costly-forms/scans/fixed-repeats.mts';

const CUTTING = new Set(['clear', 'delete', 'pop', 'shift', 'splice']);
const KEEPING = new Set(['add', 'push', 'set', 'unshift']);
const COMPARING = new Set(['<', '<=', '>', '>=']);
const FEW_BYTES = 4096;

type Site = TSESTree.AssignmentExpression;

function written(sourceCode: SourceCode, node: TSESTree.Node, target: string): boolean {
  const text = sourceCode.getText(node);
  return text === target || target.startsWith(`${text}.`);
}

export function rewrites(
  sourceCode: SourceCode,
  { region, site }: { region: TSESTree.Node; site: Site },
  holds: (node: TSESTree.Node) => boolean = () => true,
): boolean {
  const target = sourceCode.getText(site.left);
  return allNodes(region).some(
    (node) =>
      node !== site.left &&
      node.parent !== site &&
      (node.type === AST_NODE_TYPES.Identifier || node.type === AST_NODE_TYPES.MemberExpression) &&
      isAssignmentTarget(node) &&
      written(sourceCode, node, target) &&
      holds(node),
  );
}

function methodOf(call: TSESTree.CallExpression): string | undefined {
  return call.callee.type === AST_NODE_TYPES.MemberExpression ? memberName(call.callee) : undefined;
}

function cuts(sourceCode: SourceCode, node: TSESTree.Node, target: string): boolean {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return (
      memberName(node) === 'length' &&
      isAssignmentTarget(node) &&
      sourceCode.getText(node.object) === target
    );
  }
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    CUTTING.has(methodOf(node) ?? '') &&
    sourceCode.getText(node.callee.object) === target
  );
}

export function keepsSnapshots(
  sourceCode: SourceCode,
  region: TSESTree.Node,
  target: string,
): boolean {
  return allNodes(region).some((node) => keepsCopy(sourceCode, node, target));
}

function keepsCopy(sourceCode: SourceCode, node: TSESTree.Node, target: string): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    KEEPING.has(methodOf(node) ?? '') &&
    node.arguments.some((argument) => sourceCode.getText(argument) === target) &&
    !(
      node.callee.type === AST_NODE_TYPES.MemberExpression &&
      sourceCode.getText(node.callee.object) === target
    )
  );
}

function ownMethodWrites(sourceCode: SourceCode, node: TSESTree.Node, site: Site): boolean {
  if (
    node.type !== AST_NODE_TYPES.CallExpression ||
    node.callee.type !== AST_NODE_TYPES.MemberExpression ||
    node.callee.object.type !== AST_NODE_TYPES.ThisExpression ||
    !sourceCode.getText(site.left).startsWith('this.')
  ) {
    return false;
  }
  const name = memberName(node.callee);
  const body = ancestorsOf(node).find(
    (ancestor): ancestor is TSESTree.ClassBody => ancestor.type === AST_NODE_TYPES.ClassBody,
  );
  const method = body?.body.find(
    (element) =>
      element.type === AST_NODE_TYPES.MethodDefinition &&
      element.key.type === AST_NODE_TYPES.Identifier &&
      element.key.name === name,
  );
  return method !== undefined && rewrites(sourceCode, { region: method, site });
}

export function staysShort(sourceCode: SourceCode, region: TSESTree.Node, site: Site): boolean {
  const target = sourceCode.getText(site.left);
  return allNodes(region).some(
    (node) =>
      cuts(sourceCode, node, target) ||
      keepsCopy(sourceCode, node, target) ||
      ownMethodWrites(sourceCode, node, site),
  );
}

function comparedWith(
  sourceCode: SourceCode,
  [left, right]: readonly TSESTree.Node[],
  length: string,
): TSESTree.Node | undefined {
  if (left !== undefined && sourceCode.getText(left) === length) {
    return right;
  }
  return right !== undefined && sourceCode.getText(right) === length ? left : undefined;
}

export function readsUntilEnough(
  sourceCode: SourceCode,
  region: TSESTree.Node,
  site: Site,
): boolean {
  const target = sourceCode.getText(site.left);
  const length = `${target}.length`;
  return allNodes(region).some((node) => {
    if (node.type !== AST_NODE_TYPES.BinaryExpression || !COMPARING.has(node.operator)) {
      return false;
    }
    const [left, right] = [unwrapped(node.left), unwrapped(node.right)];
    const other = comparedWith(sourceCode, [left, right], length);
    if (other === undefined) {
      return false;
    }
    const number = numberValue(other);
    return number === undefined
      ? sourceCode.getText(other).includes(target)
      : number > 0 && number <= FEW_BYTES;
  });
}

export function isForeignBuffer(sourceCode: SourceCode, name: TSESTree.Identifier): boolean {
  const definition = variableNamed(sourceCode, name)?.defs[0];
  if (definition === undefined) {
    return false;
  }
  const { parent } = definition;
  const source =
    parent?.type === AST_NODE_TYPES.ImportDeclaration ? parent.source.value : undefined;
  return source !== 'buffer' && source !== 'node:buffer';
}

function boundBy(region: TSESTree.Node): readonly TSESTree.Node[] {
  if ('params' in region) {
    return region.params;
  }
  return region.type === AST_NODE_TYPES.ForOfStatement ||
    region.type === AST_NODE_TYPES.ForInStatement
    ? allNodes(region.left)
    : [];
}

function loopNames(region: TSESTree.Node): TSESTree.Identifier[] {
  return boundBy(region)
    .flatMap((node) => allNodes(node))
    .filter((node): node is TSESTree.Identifier => node.type === AST_NODE_TYPES.Identifier);
}

function forOneKey(sourceCode: SourceCode, region: TSESTree.Node, site: Site): boolean {
  const names = loopNames(region).map(({ name }) => name);
  if (
    site.right.type !== AST_NODE_TYPES.ObjectExpression ||
    keyedByElement(sourceCode, site.right, site)
  ) {
    return false;
  }
  const chain = [site, ...ancestorsOf(site)];
  return chain.some((node, at) => {
    if (node.type !== AST_NODE_TYPES.IfStatement || chain[at - 1] !== node.consequent) {
      return false;
    }
    const test = unwrapped(node.test);
    return (
      test.type === AST_NODE_TYPES.BinaryExpression &&
      test.operator === '===' &&
      test.right.type === AST_NODE_TYPES.Literal &&
      typeof test.right.value === 'string' &&
      names.some((name) => referencesName(test.left, name))
    );
  });
}

function computedKeys(value: TSESTree.ObjectExpression): TSESTree.Node[] {
  return value.properties.flatMap((property) =>
    property.type === AST_NODE_TYPES.Property && property.computed ? [property.key] : [],
  );
}

function keyedByElement(
  sourceCode: SourceCode,
  value: TSESTree.ObjectExpression,
  site: Site,
): boolean {
  const chain: TSESTree.Node[] = [site, ...ancestorsOf(site)];
  return computedKeys(value).some((key) =>
    chain.some((node) => readsElement(sourceCode, key, node)),
  );
}

function sameEveryPass(sourceCode: SourceCode, site: Site): boolean {
  const value = unwrapped(site.right);
  if (value.type !== AST_NODE_TYPES.ObjectExpression) {
    return false;
  }
  const spreads = value.properties.filter(
    (property) => property.type === AST_NODE_TYPES.SpreadElement,
  );
  return (
    computedKeys(value).length > 0 &&
    spreads.length === 1 &&
    !keyedByElement(sourceCode, value, site)
  );
}

export function addsNothingNew(sourceCode: SourceCode, region: TSESTree.Node, site: Site): boolean {
  return forOneKey(sourceCode, region, site) || sameEveryPass(sourceCode, site);
}

export function addsEntry(sourceCode: SourceCode, container: TSESTree.Node): boolean {
  if (container.type === AST_NODE_TYPES.ArrayExpression) {
    return container.elements.length > 1;
  }
  if (container.type !== AST_NODE_TYPES.ObjectExpression) {
    return false;
  }
  const base = container.properties
    .filter((property) => property.type === AST_NODE_TYPES.SpreadElement)
    .slice(0, 1)
    .map((spread) => sourceCode.getText(spread.argument))
    .join('');
  return container.properties.some((property) => {
    if (property.type !== AST_NODE_TYPES.Property || !property.computed) {
      return false;
    }
    const read = `${base}[${sourceCode.getText(property.key)}]`;
    return !allNodes(property.value).some((node) => replaces(sourceCode, node, read));
  });
}

function replaces(sourceCode: SourceCode, node: TSESTree.Node, read: string): boolean {
  const { parent } = node;
  if (
    parent?.type === AST_NODE_TYPES.LogicalExpression &&
    parent.operator !== '&&' &&
    parent.left === node
  ) {
    return false;
  }
  if (sourceCode.getText(node) === read) {
    return true;
  }
  return heldFrom(sourceCode, node) === read;
}

function heldFrom(sourceCode: SourceCode, node: TSESTree.Node): string | undefined {
  const held =
    node.type === AST_NODE_TYPES.Identifier ? constDeclarator(sourceCode, node) : undefined;
  return held?.init ? sourceCode.getText(held.init) : undefined;
}
