import { AST_NODE_TYPES as AST, ASTUtils, type TSESTree } from '@typescript-eslint/utils';
import { childNodes, isFunctionNode, parentOf, type Bindings, type Keys } from './syntax.mts';

const METHODS: ReadonlySet<string> = new Set([
  'all',
  'delete',
  'get',
  'head',
  'options',
  'patch',
  'post',
  'put',
  'route',
  'use',
]);

export type Step =
  | { kind: 'parser'; call: TSESTree.CallExpression }
  | { kind: 'route'; call: TSESTree.CallExpression; handlers: TSESTree.Node[] }
  | { kind: 'use'; handlers: TSESTree.Node[] }
  | { kind: 'scoped' }
  | { kind: 'passed'; callee: TSESTree.Node };

export type App = { router: boolean; parserElsewhere: boolean; steps: Step[] };

type Placed = { call: TSESTree.CallExpression; step: Step };

function isPath(node: TSESTree.Node): boolean {
  if (node.type === AST.Literal) {
    return typeof node.value === 'string' && (node.value.startsWith('/') || node.value === '*');
  }
  if (node.type === AST.ArrayExpression) {
    return node.elements.every((element) => element !== null && isPath(element));
  }
  return node.type === AST.TemplateLiteral;
}

function propertyName(callee: TSESTree.Node): string | undefined {
  return callee.type === AST.MemberExpression
    ? (ASTUtils.getPropertyName(callee) ?? undefined)
    : undefined;
}

function objectName(callee: TSESTree.Node): string | undefined {
  return callee.type === AST.MemberExpression && callee.object.type === AST.Identifier
    ? callee.object.name
    : undefined;
}

function parses(argument: TSESTree.Node, parsers: ReadonlySet<string>): boolean {
  if (argument.type !== AST.CallExpression) {
    return false;
  }
  const { callee } = argument;
  if (callee.type === AST.MemberExpression) {
    const method = propertyName(callee);
    return parsers.has(objectName(callee) ?? '') && (method === 'json' || method === 'urlencoded');
  }
  return (
    callee.type === AST.Identifier && ['json', 'urlencoded', 'bodyParser'].includes(callee.name)
  );
}

function stepOf(call: TSESTree.CallExpression, method: string, parsers: ReadonlySet<string>): Step {
  const first = call.arguments[0];
  const pathed = first !== undefined && isPath(first);
  const handlers: TSESTree.Node[] = call.arguments.slice(pathed ? 1 : 0);
  if (method === 'route') {
    return { kind: 'route', call, handlers: [call] };
  }
  const parsing = handlers.filter((handler) => parses(handler, parsers)).length;
  if (method === 'use' && parsing > 0 && (pathed || parsing < handlers.length)) {
    return { kind: 'scoped' };
  }
  const router = handlers.some(
    (handler) => handler.type === AST.Identifier && handler.name.toLowerCase().includes('rout'),
  );
  if (method !== 'use' || pathed || router) {
    return { kind: 'route', call, handlers };
  }
  return handlers.some((handler) => parses(handler, parsers))
    ? { kind: 'parser', call }
    : { kind: 'use', handlers };
}

function registration(
  call: TSESTree.CallExpression,
  app: string,
  parsers: ReadonlySet<string>,
): Step | undefined {
  const { callee } = call;
  if (callee.type === AST.MemberExpression && !callee.computed && objectName(callee) === app) {
    const method = propertyName(callee) ?? '';
    const registers =
      METHODS.has(method) &&
      call.arguments.length > (method === 'use' || method === 'route' ? 0 : 1);
    return registers ? stepOf(call, method, parsers) : undefined;
  }
  const handed = call.arguments.some(
    (given) => given.type === AST.Identifier && given.name === app,
  );
  const serves =
    callee.type === AST.Identifier && ['createServer', 'request'].includes(callee.name);
  return handed && !serves ? { kind: 'passed', callee } : undefined;
}

function blockOf(call: TSESTree.Node): TSESTree.Node | undefined {
  let at = parentOf(call);
  while (
    at?.type === AST.AwaitExpression ||
    at?.type === AST.VariableDeclarator ||
    at?.type === AST.VariableDeclaration
  ) {
    at = parentOf(at);
  }
  const block = at?.type === AST.ExpressionStatement ? parentOf(at) : at;
  return block?.type === AST.Program || block?.type === AST.BlockStatement ? block : undefined;
}

function isAbove(node: TSESTree.Node, other: TSESTree.Node): boolean {
  for (let up = parentOf(node); up !== undefined; up = parentOf(up)) {
    if (up === other) {
      return true;
    }
  }
  return false;
}

function inOrder(call: TSESTree.Node, home: TSESTree.Node): boolean {
  const block = blockOf(call);
  if (block === undefined || (block !== home && !isAbove(block, home))) {
    return false;
  }
  for (let up = parentOf(call); up !== undefined && up !== home; up = parentOf(up)) {
    const conditional =
      up.type.endsWith('Statement') &&
      up.type !== AST.ExpressionStatement &&
      up.type !== AST.BlockStatement;
    const parent = parentOf(up);
    const invoked = parent?.type === AST.CallExpression && parent.callee === up;
    if (conditional || (isFunctionNode(up) && !invoked)) {
      return false;
    }
  }
  return true;
}

function createsApp(init: TSESTree.Node | null, express: ReadonlySet<string>): boolean {
  if (init?.type !== AST.CallExpression) {
    return false;
  }
  if (init.callee.type === AST.MemberExpression) {
    return propertyName(init.callee) === 'Router' && express.has(objectName(init.callee) ?? '');
  }
  return init.callee.type === AST.Identifier && express.has(init.callee.name);
}

function homeOf(declarator: TSESTree.VariableDeclarator): TSESTree.Node | undefined {
  const home = parentOf(declarator.parent);
  return home?.type === AST.ExportNamedDeclaration ? parentOf(home) : home;
}

const FOLLOWED: ReadonlySet<string> = new Set([
  AST.MemberExpression,
  AST.CallExpression,
  AST.ReturnStatement,
  AST.ExportDefaultDeclaration,
  AST.ExportSpecifier,
]);

function isExports(target: TSESTree.Node): boolean {
  const object = objectName(target);
  return object === 'module' || object === 'exports';
}

function onlyFollowed(nodes: readonly TSESTree.Node[], name: string): boolean {
  let declared = 0;
  const followed = nodes.every((node) => {
    if (node.type !== AST.Identifier || node.name !== name) {
      return true;
    }
    const parent = parentOf(node);
    if (parent?.type === AST.VariableDeclarator && parent.id === node) {
      declared += 1;
      return true;
    }
    if (parent?.type === AST.AssignmentExpression) {
      return isExports(parent.left);
    }
    return parent !== undefined && FOLLOWED.has(parent.type);
  });
  return followed && declared === 1;
}

function createsRouter(init: TSESTree.Node | null): boolean {
  if (init?.type !== AST.CallExpression) {
    return false;
  }
  const name = init.callee.type === AST.Identifier ? init.callee.name : propertyName(init.callee);
  return name === 'Router';
}

export function apps(program: TSESTree.Program, bindings: Bindings, keys: Keys): App[] {
  const boundTo = (module: string): string[] =>
    [...bindings].filter(([, bound]) => bound === module).map(([name]) => name);
  const express = new Set(boundTo('express'));
  if (express.size === 0) {
    return [];
  }
  const parsers = new Set([...express, ...boundTo('body-parser')]);
  const nodes = [...childNodes(program, keys)];
  const calls = nodes.filter((node) => node.type === AST.CallExpression);
  const parserElsewhere = calls.some(
    (call) => parses(call, parsers) && parentOf(call)?.type !== AST.CallExpression,
  );
  return nodes.flatMap((node) => {
    if (node.type !== AST.VariableDeclarator || node.id.type !== AST.Identifier) {
      return [];
    }
    const home = homeOf(node);
    const { name } = node.id;
    if (home === undefined || !createsApp(node.init, express) || !onlyFollowed(nodes, name)) {
      return [];
    }
    const placed: Placed[] = calls
      .flatMap((call) => {
        const step = registration(call, name, parsers);
        return step === undefined ? [] : [{ call, step }];
      })
      .toSorted((left, right) => left.call.range[0] - right.call.range[0]);
    const ordered = placed.every(({ call, step }) => step.kind === 'passed' || inOrder(call, home));
    const steps = placed.map(({ step }) => step);
    return ordered ? [{ router: createsRouter(node.init), parserElsewhere, steps }] : [];
  });
}
