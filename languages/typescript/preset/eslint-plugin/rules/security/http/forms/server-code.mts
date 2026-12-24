import path from 'node:path';
import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { loadedModules } from '../../imported-names.mts';
import { depthFirst, nameOf, nodeChildren, type SourceCode } from '../../../typed/node-views.mts';
import type { Context } from '../../security-values.mts';

export const SERVER_FRAMEWORKS = [
  '@nestjs/core',
  'express',
  'fastify',
  'hono',
  'koa',
  '@hapi/hapi',
  'restify',
  '@adonisjs/core',
  '@feathersjs/feathers',
  '@apollo/server',
  'graphql-yoga',
  'elysia',
  'h3',
];
const SERVER_MODULES = new Set([...SERVER_FRAMEWORKS, 'server-only']);
const NODE_ONLY =
  /^(?:node:)?(?:fs|https?|http2|net|tls|dns|child_process|cluster|worker_threads|async_hooks|os)(?:\/|$)/u;
const RUNTIME_GLOBALS = new Set<string | undefined>([
  'process',
  'window',
  'document',
  'navigator',
  'self',
  'importScripts',
]);
const SERVER_PATH = /(?:^|\/)(?:app\/(?:.+\/)?route\.[jt]s$|pages\/api\/)/u;

function runsOnServer(module: string): boolean {
  return SERVER_MODULES.has(module) || NODE_ONLY.test(module);
}

function hasDirective(program: TSESTree.Program, directive: string): boolean {
  return program.body.some(
    (statement) =>
      statement.type === AST_NODE_TYPES.ExpressionStatement && statement.directive === directive,
  );
}

function testsWhereItRuns(sourceCode: SourceCode): boolean {
  return [...depthFirst<TSESTree.Node>(sourceCode.ast, nodeChildren)].some(
    (node) =>
      node.type === AST_NODE_TYPES.UnaryExpression &&
      node.operator === 'typeof' &&
      RUNTIME_GLOBALS.has(nameOf(node.argument)),
  );
}

export function isServerCode({ sourceCode, cwd, filename }: Context): boolean {
  const program = sourceCode.ast;
  const file = path.relative(cwd, filename).split(path.sep).join('/');
  return (
    !hasDirective(program, 'use client') &&
    (hasDirective(program, 'use server') ||
      SERVER_PATH.test(file) ||
      (loadedModules(sourceCode).some(runsOnServer) && !testsWhereItRuns(sourceCode)))
  );
}
