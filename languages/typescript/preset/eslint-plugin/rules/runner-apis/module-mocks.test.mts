import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { expect, it } from 'vitest';
import { programOf } from '../../test-support/parser-program.mts';
import { mockedModules, mockKindsOf } from './module-mocks.mts';

function lastCall(program: TSESTree.Program): TSESTree.CallExpression {
  const last = program.body.at(-1);
  const call = last?.type === AST_NODE_TYPES.ExpressionStatement ? last.expression : undefined;
  if (call?.type !== AST_NODE_TYPES.CallExpression) {
    throw new TypeError('Expected a call as the last statement.');
  }
  return call;
}

function mocked(code: string): (string | undefined)[] {
  const program = programOf(code);
  return mockedModules(mockKindsOf(program), lastCall(program));
}

it.each([
  ["vi.mock('react')"],
  ["vi.mock(import('react'))"],
  ["jest.unstable_mockModule('react', make)"],
  ["import { vi as v } from 'vitest'; v.doMock('react')"],
  ["import { 'jest' as j } from '@jest/globals'; j.mock('react')"],
  ["import { mock } from 'node:test'; mock.module('react')"],
  ["context.mock.module('react')"],
  ["import replace from 'mock-require'; replace('react')"],
  ["import * as td from 'testdouble'; td.replace('react')"],
  ["import quibble from 'quibble'; quibble.esm('react')"],
  ["const replace = require('mock-require'); replace('react')"],
  ["const { mock: m } = require('node:test'); m.module('react')"],
  ["import load from 'proxyquire'; load('./a', { react: stub })"],
  ["const load = require('proxyquire').noCallThru(); load.load('./a', { 'react': stub })"],
  ["import esmock from 'esmock'; esmock.strict('./a', { react: stub, ...more })"],
])('names the module replaced in %s', (code) => {
  expect(mocked(code)).toEqual(['react']);
});

it.each([
  ['vi.fn()'],
  ["vi[name]('react')"],
  ["load('react')"],
  ["(() => {})('react')"],
  ["a.b.mock('react')"],
  ["import type { vi as v } from 'vitest'; v.mock('react')"],
  ["import { describe as d } from 'vitest'; d.mock('react')"],
  ["import esmock from 'esmock'; esmock.load('./a', { react: stub })"],
  ["import esmock from 'esmock'; esmock.strict('./a', stubs)"],
  ["const quibble = require('quibble').reset(); quibble('react')"],
  ["const [replace] = require('mock-require'); replace('react')"],
  ["const { mock } = require('node:test')(); mock('react')"],
  ["const { mock: { m }, ...rest } = require('node:test'); m.module('react')"],
  ["const m = require('node:test'); m.module('react')"],
  ["let quibble; quibble('react')"],
])('finds no replaced module in %s', (code) => {
  expect(mocked(code)).toEqual([]);
});

it.each([
  ['vi.mock(name)'],
  ['vi.mock()'],
  ["import load from 'proxyquire'; load('./a', { [name]: stub })"],
])('cannot name the module replaced in %s', (code) => {
  expect(mocked(code)).toEqual([undefined]);
});
