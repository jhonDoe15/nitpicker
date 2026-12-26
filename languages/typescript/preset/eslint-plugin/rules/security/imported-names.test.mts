import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { expect, it } from 'vitest';
import { probed } from '../../test-support/probes/probe.mts';
import { importedBindings, type ImportedBinding } from './imported-names.mts';

function bindings(code: string): string[] {
  const [found] = probed(code, 'Program', (node) =>
    node.type === AST_NODE_TYPES.Program
      ? importedBindings(node)
      : new Map<string, ImportedBinding>(),
  );
  return [...(found ?? [])].map(([local, { module, name }]) => `${local}: ${module} ${name}`);
}

it.each([
  [
    "import a, { b, c as d, 'e-f' as g } from 'm';",
    ['a: m default', 'b: m b', 'd: m c', 'g: m e-f'],
  ],
  ["import { default as a } from 'm';", ['a: m default']],
  ["import * as a from 'm';", ['a: m default']],
  ["import type { a } from 'm';", []],
  ["import { a } from 'm';\nimport { b } from 'n';", ['a: m a', 'b: n b']],
  ["import a = require('m');", ['a: m default']],
  ['import a = B.C;', []],
  ["const a = require('m');", ['a: m default']],
  ["const a = require('m').default;", ['a: m default']],
  ["const a = await import('m');", ['a: m default']],
  ["const a = (require('m') as object);", ['a: m default']],
  [
    "const { a, b: c, 'd': e, [`f`]: g, 1: h } = require('m');",
    ['a: m a', 'c: m b', 'e: m d', 'g: m f', 'h: m 1'],
  ],
  ["const { a = 1, b: { c }, [d]: e, ...rest } = require('m');", []],
  ["const [a] = require('m');", []],
  ["const a = require('m').b;", []],
  ["const a = require('m')['b'];", []],
  ['const a = require();', []],
  ["const a = load('m');", []],
  ["const a = b.require('m');", []],
  ["const a = require('m');\nconst b = require('n');", ['a: m default', 'b: n default']],
  ["import 'm';\nlet a;", []],
  ['run();', []],
])('names what %s binds', (code, expected) => {
  expect(bindings(code).sort()).toEqual(expected);
});
