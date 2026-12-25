import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../../../analysis/constant-resolution.mts';
import {
  annotationOf,
  constantValue,
  declarationAt,
} from '../../../../analysis/imported/source-modules.mts';
import { functionBinding, nameOf, type FileContext } from '../../../../typed/node-views.mts';
import { isFunction, type FunctionNode } from '../../../../typed/syntax-views.mts';
import {
  calledMember,
  memberChain,
  memberName,
  outerOf,
  returnedExpression,
  unwrapped,
} from '../../repeated-runs.mts';
import { isGrownAnywhere } from './growth/growth.mts';
import { ITEM_FIRST } from './growth/handed-on.mts';
import { DEFAULTED, keyOf, pathTo } from './destructured-names.mts';
import { ANY_MEMBER, everyWay, type Next, type Stated } from './ways.mts';
import { statedStep } from './stated-types.mts';

type VariableDefinition = TSESLint.Scope.Definitions.VariableDefinition;

const { DefinitionType } = TSESLint.Scope;
const SAME_ITEMS: ReadonlySet<string | undefined> = new Set([
  'filter',
  'reverse',
  'slice',
  'toReversed',
  'toSorted',
]);
const OBJECT_LISTS: ReadonlySet<string | undefined> = new Set(['entries', 'keys']);
const CLIMBING = /ancestor|chain|climb/iu;

function isWrittenProperty(entry: TSESTree.ObjectLiteralElement): entry is TSESTree.Property {
  return entry.type === AST_NODE_TYPES.Property && keyOf(entry) !== undefined;
}

function objectStep(at: Stated, { properties }: TSESTree.ObjectExpression): Next {
  const [wanted, ...path] = at.path;
  if (properties.length === 0 || !properties.every(isWrittenProperty)) {
    return false;
  }
  if (wanted === undefined) {
    return true;
  }
  const read = properties.filter((entry) => wanted === ANY_MEMBER || keyOf(entry) === wanted);
  return read.length > 0 && read.map(({ value: node }) => ({ ...at, node, path }));
}

function isWrittenItem(
  item: TSESTree.ArrayExpression['elements'][number],
): item is TSESTree.Expression {
  return item !== null && item.type !== AST_NODE_TYPES.SpreadElement;
}

function arrayStep(at: Stated, { elements }: TSESTree.ArrayExpression): Next {
  if (elements.length === 0 || !elements.every(isWrittenItem)) {
    return false;
  }
  const [wanted, ...path] = at.path;
  return (
    wanted === undefined ||
    (wanted === ANY_MEMBER && elements.map((node) => ({ ...at, node, path })))
  );
}

function readsParent(fn: FunctionNode): boolean {
  const item = nameOf(fn.params[0]);
  const returned = returnedExpression(fn);
  const ways =
    returned?.type === AST_NODE_TYPES.ConditionalExpression
      ? [returned.consequent, returned.alternate]
      : [returned];
  return ways.some(
    (way) =>
      way?.type === AST_NODE_TYPES.MemberExpression &&
      memberName(way) === 'parent' &&
      item !== undefined &&
      nameOf(way.object) === item,
  );
}

function climbsParents(call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  return (
    callee.type === AST_NODE_TYPES.Identifier &&
    CLIMBING.test(callee.name) &&
    call.arguments.some((argument) => isFunction(argument) && readsParent(argument))
  );
}

function objectRead(at: Stated, call: TSESTree.CallExpression, name: string | undefined): Next {
  const [listed] = call.arguments;
  const isRead = name === 'values' || (OBJECT_LISTS.has(name) && at.path.length === 0);
  return isRead && listed !== undefined && [{ ...at, node: listed }];
}

function callStep(at: Stated, call: TSESTree.CallExpression): Next {
  const member = calledMember(call);
  if (member === undefined) {
    return at.path.length === 0 && climbsParents(call);
  }
  const name = memberName(member);
  if (nameOf(member.object) === 'Object') {
    return objectRead(at, call, name);
  }
  const isKept = SAME_ITEMS.has(name) || (name === 'map' && at.path.length === 0);
  return isKept && [{ ...at, node: member.object }];
}

function importedStep(at: Stated, node: TSESTree.Node): Next {
  const found = declarationAt(at.module, node);
  const value = found && constantValue(found);
  if (found === undefined || value === undefined) {
    return false;
  }
  const { module, definition } = found;
  const variable = findVariable(module, definition.name, String(nameOf(definition.name)));
  return (
    variable !== undefined && !isGrownAnywhere(module, variable) && [{ ...at, module, node: value }]
  );
}

function isGrownFrom({ module }: Stated, member: TSESTree.MemberExpression): boolean {
  const root = memberChain(member).at(-1);
  const variable =
    root?.type === AST_NODE_TYPES.Identifier ? findVariable(module, root, root.name) : undefined;
  return variable !== undefined && isGrownAnywhere(module, variable);
}

function memberStep(at: Stated, member: TSESTree.MemberExpression): Next {
  const imported = !isGrownFrom(at, member) && importedStep(at, member);
  if (imported !== false) {
    return imported;
  }
  const read = member.computed ? ANY_MEMBER : (memberName(member) ?? ANY_MEMBER);
  return [{ ...at, node: member.object, path: [read, ...at.path] }];
}

function isPrivate(fn: FunctionNode): boolean {
  const declaration = fn.type === AST_NODE_TYPES.FunctionDeclaration ? fn : fn.parent.parent;
  const type = declaration?.parent?.type;
  return (
    type !== AST_NODE_TYPES.ExportNamedDeclaration &&
    type !== AST_NODE_TYPES.ExportDefaultDeclaration
  );
}

function argumentAt(use: TSESTree.Node, index: number): TSESTree.Node | undefined {
  const call = use.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression || call.callee !== use) {
    return undefined;
  }
  const given = call.arguments.slice(0, index + 1);
  return given.some(({ type }) => type === AST_NODE_TYPES.SpreadElement) ? undefined : given[index];
}

function givenByCallers(at: Stated, fn: FunctionNode, index: number): Next {
  const name = functionBinding(fn);
  const variable = name && findVariable(at.module, name, name.name);
  if (variable === undefined || !isPrivate(fn)) {
    return false;
  }
  const given = variable.references
    .filter(({ init }) => init !== true)
    .map(({ identifier }) => argumentAt(identifier, index));
  const known = given.filter((node) => node !== undefined);
  return (
    known.length > 0 && known.length === given.length && known.map((node) => ({ ...at, node }))
  );
}

function givenByList(at: Stated, fn: FunctionNode, index: number): Next {
  const call = outerOf(fn).parent;
  const list = call?.type === AST_NODE_TYPES.CallExpression ? calledMember(call) : undefined;
  const isItem = index === 0 && list !== undefined && ITEM_FIRST.has(memberName(list));
  return isItem && [{ ...at, node: list.object, path: [ANY_MEMBER, ...at.path] }];
}

function parameterStep(at: Stated, fn: FunctionNode, name: TSESTree.Node): Next {
  const found = fn.params
    .map((pattern, index) => ({ pattern, index, read: pathTo(name, pattern) }))
    .find(({ read }) => read !== undefined);
  if (found?.read === undefined) {
    return false;
  }
  const { pattern, index, read } = found;
  const inside = { ...at, path: [...read, ...at.path] };
  const stated = annotationOf(
    pattern.type === AST_NODE_TYPES.AssignmentPattern ? pattern.left : pattern,
  );
  const declared = [...read.filter((step) => step !== DEFAULTED), ...at.path];
  if (stated !== undefined && everyWay({ ...at, node: stated, path: declared }, statedStep)) {
    return true;
  }
  const given = givenByList(inside, fn, index);
  return given === false ? givenByCallers(inside, fn, index) : given;
}

function variableStep(at: Stated, { node, parent }: VariableDefinition, name: TSESTree.Node): Next {
  const read = pathTo(name, node.id);
  if (read === undefined || parent.kind !== 'const') {
    return false;
  }
  const loop = parent.parent;
  const path = [...read, ...at.path];
  if (loop.type === AST_NODE_TYPES.ForOfStatement && loop.left === parent) {
    return [{ ...at, node: loop.right, path: [ANY_MEMBER, ...path] }];
  }
  return node.init !== null && [{ ...at, node: node.init, path }];
}

function definitionStep(
  at: Stated,
  definition: TSESLint.Scope.Definition,
  node: TSESTree.Identifier,
): Next {
  if (definition.type === DefinitionType.Parameter) {
    return isFunction(definition.node) && parameterStep(at, definition.node, definition.name);
  }
  if (definition.type === DefinitionType.ImportBinding) {
    return importedStep(at, node);
  }
  return (
    definition.type === DefinitionType.Variable && variableStep(at, definition, definition.name)
  );
}

function identifierStep(at: Stated, node: TSESTree.Identifier): Next {
  const variable = findVariable(at.module, node, node.name);
  const [definition, more] = variable?.defs ?? [];
  if (variable === undefined || definition === undefined || more !== undefined) {
    return false;
  }
  return !isGrownAnywhere(at.module, variable) && definitionStep(at, definition, node);
}

function writtenStep(at: Stated, node: TSESTree.Node): Next {
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return arrayStep(at, node);
  }
  if (node.type === AST_NODE_TYPES.ObjectExpression) {
    return objectStep(at, node);
  }
  return (
    node.type === AST_NODE_TYPES.ConditionalExpression &&
    [node.consequent, node.alternate].map((way) => ({ ...at, node: way }))
  );
}

function valueStep(at: Stated): Next {
  const node = unwrapped(at.node);
  if (node.type === AST_NODE_TYPES.Identifier) {
    return identifierStep(at, node);
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return memberStep(at, node);
  }
  return node.type === AST_NODE_TYPES.CallExpression ? callStep(at, node) : writtenStep(at, node);
}

export function isPassedShort(module: FileContext, node: TSESTree.Node): boolean {
  return everyWay({ module, node, path: [] }, valueStep);
}
