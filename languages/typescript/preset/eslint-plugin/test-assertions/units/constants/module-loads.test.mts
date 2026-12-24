import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { importedModule, loadedModule } from '../../copied-constants/module-loads.mts';
import { parsedNodes, parsedProgram } from '../../../test-support/parsing/parsed.mts';

function loads(code: string): unknown[] {
  return parsedNodes(code).flatMap((node) =>
    node.type === AST_NODE_TYPES.CallExpression ||
    node.type === AST_NODE_TYPES.ImportExpression ||
    node.type === AST_NODE_TYPES.TSImportEqualsDeclaration
      ? [loadedModule(node)]
      : [],
  );
}

function isImport(node: TSESTree.Node): node is TSESTree.ImportDeclaration {
  return node.type === AST_NODE_TYPES.ImportDeclaration;
}

function whole(specifier: string) {
  return { specifier, names: new Map(), whole: true };
}

function named(specifier: string, names: [string, string[]][]) {
  return { specifier, names: new Map(names), whole: false };
}

describe('loadedModule', () => {
  it.each([
    [
      "const { a, b: c = 1 } = require('m');",
      named('m', [
        ['a', ['a']],
        ['b', ['c']],
      ]),
    ],
    ["const { 'my-name': x } = require('m');", named('m', [['my-name', ['x']]])],
    ["const { a, ...rest } = await import('m');", named('m', [['a', ['a']]])],
    ["const { [key]: x, b: { c } } = require('m');", whole('m')],
    ["const all = require('m');", whole('m')],
    ["[require('m')];", whole('m')],
    ["require('m');", whole('m')],
    ["import all = require('m');", whole('m')],
    ["const x = jest.requireActual('m');", whole('m')],
  ])('reads what %s binds', (code, expected) => {
    expect(loads(code)).toStrictEqual([expected]);
  });

  it.each([
    'require(name);',
    'import(name);',
    'load("m");',
    "a.b('m');",
    'import type t = require("m");',
    'import alias = Space.member;',
  ])('reads no module from %s', (code) => {
    expect(loads(code)).toStrictEqual([undefined]);
  });
});

describe('importedModule', () => {
  it.each([
    ["import 'm';", whole('m')],
    ["import * as all from 'm';", whole('m')],
    ["import def from 'm';", named('m', [['default', ['def']]])],
    [
      'import { "a b" as c, type D, e } from \'m\';',
      named('m', [
        ['a b', ['c']],
        ['e', ['e']],
      ]),
    ],
  ])('reads what %s binds', (code, expected) => {
    expect(parsedProgram(code).body.filter(isImport).map(importedModule)).toStrictEqual([expected]);
  });
});
