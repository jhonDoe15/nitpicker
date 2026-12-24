import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { moduleCallee } from '../module-callee.mts';

function lastCallee(code: string) {
  return probed({ code, selector: 'CallExpression' }, (context, node) =>
    node.type === AST_NODE_TYPES.CallExpression ? moduleCallee(context, node) : undefined,
  ).at(-1);
}

const member = (module: string) => ({
  kind: 'member',
  module,
  object: 'fs',
  method: 'readFileSync',
});
const named = (method: string) => ({ kind: 'named', module: 'node:fs', method });

describe('the module a call belongs to', () => {
  it.each([
    ["import fs from 'node:fs'; fs.readFileSync('a');", member('node:fs')],
    ["import * as fs from 'fs'; fs.readFileSync('a');", member('fs')],
    ["const fs = require('node:fs'); fs.readFileSync('a');", member('node:fs')],
    ["import fs = require('node:fs'); fs.readFileSync('a');", member('node:fs')],
    ["import { readFileSync } from 'node:fs'; readFileSync('a');", named('readFileSync')],
    ["import { 'readFileSync' as read } from 'node:fs'; read('a');", named('readFileSync')],
  ])('resolves %s', (code, expected) => {
    expect(lastCallee(code)).toStrictEqual(expected);
  });

  it.each([
    "import type fs = require('node:fs'); fs.readFileSync('a');",
    "import fs = Outer.inner; fs.readFileSync('a');",
    "import type fs from 'node:fs'; fs.readFileSync('a');",
    "import { promises as fs } from 'node:fs'; fs.readFileSync('a');",
    "let fs; fs.readFileSync('a');",
    "const { fs } = require('node:fs'); fs.readFileSync('a');",
    "const fs = load('node:fs'); fs.readFileSync('a');",
    "let fs = require('node:fs'); fs = other; fs.readFileSync('a');",
    "fs.readFileSync('a');",
    "import fs from 'node:fs'; fs['readFileSync']('a');",
    "import fs from 'node:fs'; fs?.readFileSync('a');",
    "import fs from 'node:fs'; fs.promises.readFile('a');",
    "import type { readFileSync } from 'node:fs'; readFileSync('a');",
    "import { type readFileSync } from 'node:fs'; readFileSync('a');",
    "const readFileSync = load(); readFileSync('a');",
    "(() => 1)('a');",
  ])('does not resolve %s', (code) => {
    expect(lastCallee(code)).toBeUndefined();
  });
});
