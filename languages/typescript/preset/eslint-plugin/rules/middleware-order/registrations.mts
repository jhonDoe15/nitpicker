import {
  AST_NODE_TYPES as AST,
  ASTUtils,
  type TSESLint,
  type TSESTree,
} from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../shared/lists/lists.mts';
import { childNodes, isFunctionNode, parentOf, type Bindings } from './syntax.mts';

const ROUTE = 'route';
const METHODS: ReadonlySet<string> = new Set([
  'all',
  'delete',
  'get',
  'head',
  'options',
  'patch',
  'post',
  'put',
  ROUTE,
  'use',
]);

export type Step =
  | { kind: 'parser'; call: TSESTree.CallExpression }
  | { kind: typeof ROUTE; call: TSESTree.CallExpression; handlers: TSESTree.Node[] }
  | { kind: 'use'; handlers: TSESTree.Node[] }
  | { kind: 'scoped' }
  | { kind: 'passed'; callee: TSESTree.Node };

export type App = { router: boolean; parserElsewhere: boolean; steps: Step[] };

type Placed = { call: TSESTree.CallExpression; step: Step };

function isPathText(node: TSESTree.Node): boolean {
  if (node.type === AST.Literal) {
    return typeof node.value === 'string' && (node.value.startsWith('/') || node.value === '*');
  }
  return node.type === AST.TemplateLiteral;
}

function isPath(node: TSESTree.Node): boolean {
  const pending = [node];
  for (const next of pending) {
    if (next.type === AST.ArrayExpression) {
      appendAll(
        pending,
        next.elements.filter((element) => element !== null),
      );
    } else if (!isPathText(next)) {
      return false;
    }
  }
  return true;
}

function propertyName(callee: TSESTree.MemberExpression): string | undefined {
  return ASTUtils.getPropertyName(callee) ?? undefined;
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

type Registered = {
  readonly call: TSESTree.CallExpression;
  readonly pathed: boolean;
  readonly handlers: TSESTree.Node[];
};

function usedStep({ call, pathed, handlers }: Registered, parsers: ReadonlySet<string>): Step {
  const parsing = handlers.filter((handler) => parses(handler, parsers)).length;
  if (parsing > 0 && (pathed || parsing < handlers.length)) {
    return { kind: 'scoped' };
  }
  const router = handlers.some(
    (handler) => handler.type === AST.Identifier && handler.name.toLowerCase().includes('rout'),
  );
  if (pathed || router) {
    return { kind: ROUTE, call, handlers };
  }
  return parsing > 0 ? { kind: 'parser', call } : { kind: 'use', handlers };
}

function stepOf(call: TSESTree.CallExpression, method: string, parsers: ReadonlySet<string>): Step {
  if (method === ROUTE) {
    return { kind: ROUTE, call, handlers: [call] };
  }
  const first = call.arguments[0];
  const pathed = first !== undefined && isPath(first);
  const handlers: TSESTree.Node[] = call.arguments.slice(pathed ? 1 : 0);
  return method === 'use'
    ? usedStep({ call, pathed, handlers }, parsers)
    : { kind: ROUTE, call, handlers };
}

function registers(call: TSESTree.CallExpression, method: string): boolean {
  const others = method === 'use' || method === ROUTE ? 0 : 1;
  return METHODS.has(method) && call.arguments.length > others;
}

function registration(
  call: TSESTree.CallExpression,
  app: string,
  parsers: ReadonlySet<string>,
): Step | undefined {
  const { callee } = call;
  if (callee.type === AST.MemberExpression && !callee.computed && objectName(callee) === app) {
    const method = String(propertyName(callee));
    return registers(call, method) ? stepOf(call, method, parsers) : undefined;
  }
  return passed(call, app);
}

function passed(call: TSESTree.CallExpression, app: string): Step | undefined {
  const { callee } = call;
  const handed = call.arguments.some(
    (given) => given.type === AST.Identifier && given.name === app,
  );
  const serves =
    callee.type === AST.Identifier && ['createServer', 'request'].includes(callee.name);
  return handed && !serves ? { kind: 'passed', callee } : undefined;
}

type Source = Readonly<TSESLint.SourceCode>;

function ancestorsOf(source: Source, node: TSESTree.Node): TSESTree.Node[] {
  return source.getAncestors(node).toReversed();
}

function blockOf(source: Source, call: TSESTree.Node): TSESTree.Node | undefined {
  const at = ancestorsOf(source, call).find(
    (up) =>
      up.type !== AST.AwaitExpression &&
      up.type !== AST.VariableDeclarator &&
      up.type !== AST.VariableDeclaration,
  );
  const block = at?.type === AST.ExpressionStatement ? parentOf(at) : at;
  return block?.type === AST.Program || block?.type === AST.BlockStatement ? block : undefined;
}

function isConditional(up: TSESTree.Node): boolean {
  const statement =
    up.type.endsWith('Statement') &&
    up.type !== AST.ExpressionStatement &&
    up.type !== AST.BlockStatement;
  if (statement || !isFunctionNode(up)) {
    return statement;
  }
  const parent = parentOf(up);
  return parent?.type !== AST.CallExpression || parent.callee !== up;
}

function inOrder(source: Source, call: TSESTree.Node, home: TSESTree.Node): boolean {
  const block = blockOf(source, call);
  if (block === undefined || (block !== home && !ancestorsOf(source, block).includes(home))) {
    return false;
  }
  const ancestors = ancestorsOf(source, call);
  return !ancestors.slice(0, ancestors.indexOf(home)).some(isConditional);
}

const ROUTER = 'Router';

function isRouterMember(callee: TSESTree.MemberExpression, express: ReadonlySet<string>): boolean {
  return express.has(objectName(callee) ?? '') && propertyName(callee) === ROUTER;
}

function createdBy(
  init: TSESTree.VariableDeclarator['init'],
  express: ReadonlySet<string>,
): 'app' | typeof ROUTER | undefined {
  if (init?.type !== AST.CallExpression) {
    return undefined;
  }
  const { callee } = init;
  if (callee.type === AST.MemberExpression) {
    return isRouterMember(callee, express) ? ROUTER : undefined;
  }
  if (callee.type !== AST.Identifier || !express.has(callee.name)) {
    return undefined;
  }
  return callee.name === ROUTER ? ROUTER : 'app';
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

function boundTo(bindings: Bindings, module: string): string[] {
  return [...bindings].filter(([, bound]) => bound === module).map(([name]) => name);
}

export function apps(source: Source, program: TSESTree.Program, bindings: Bindings): App[] {
  const keys = source.visitorKeys;
  const express = new Set(boundTo(bindings, 'express'));
  if (express.size === 0) {
    return [];
  }
  const parsers = new Set([...express, ...boundTo(bindings, 'body-parser')]);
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
    const created = createdBy(node.init, express);
    if (home === undefined || created === undefined || !onlyFollowed(nodes, name)) {
      return [];
    }
    const placed: Placed[] = calls
      .flatMap((call) => {
        const step = registration(call, name, parsers);
        return step === undefined ? [] : [{ call, step }];
      })
      .toSorted((left, right) => left.call.range[0] - right.call.range[0]);
    const ordered = placed.every(
      ({ call, step }) => step.kind === 'passed' || inOrder(source, call, home),
    );
    const steps = placed.map(({ step }) => step);
    return ordered ? [{ router: created === ROUTER, parserElsewhere, steps }] : [];
  });
}
