import { withJavascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { nativeCompilerPath } from '../../../adapters/typed-engine/compiler-binary.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import {
  createProject,
  engineDesignAnswerOf,
  factsOf,
  factsViaEngine,
  removeProject,
} from '../test-support/project.mts';

const SWITCH = 'NITPICKER_TYPED_ENGINE';
const hasEngine =
  findEngine(process.env) !== undefined &&
  nativeCompilerPath() !== undefined &&
  process.platform !== 'win32';
const roots: string[] = [];

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    removeProject(root);
  }
});

const MODEL = [
  'export class Cart {',
  '  /** @type {string[]} */',
  '  items = [];',
  '  /** @returns {string[]} */',
  '  lines() { return this.items; }',
  '}',
].join('\n');

function projectWith(source: string): string {
  const root = createProject({ files: { 'src/model.js': MODEL, 'src/case.js': source } });
  roots.push(root);
  return root;
}

function handedBack(root: string): unknown {
  vi.stubEnv(SWITCH, 'required');
  return fieldOf(engineDesignAnswerOf(root), 'handedBack');
}

function factsWith(root: string, setting: string): unknown {
  vi.stubEnv(SWITCH, setting);
  return factsViaEngine(root);
}

const READ_ALIKE = {
  'parameter types':
    '/** @param {string} a @param {number} b */\nexport function f(a, b) { return a + b; }',
  'generic return type':
    '/** @returns {Promise<Map<string, string>>} */\nexport async function f() { return new Map(); }',
  'project types': [
    "import { Cart } from './model.js';",
    '/** @param {Cart[]} carts @returns {Cart | undefined} */',
    'export function f(carts) { return carts[0]; }',
  ].join('\n'),
  'arrow return type': '/** @returns {string} */\nexport const f = () => "a";',
  'method and accessor types': [
    'export class K {',
    '  #v = 1;',
    '  /** @param {number} n @returns {number} */',
    '  twice(n) { return n * 2; }',
    '  /** @returns {number} */',
    '  get v() { return this.#v; }',
    '}',
  ].join('\n'),
  'inline parameter type': 'export function k(/** @type {string} */ s) { return s; }',
  'variable type': '/** @type {Map<string, number>} */\nexport const m = new Map();',
  'import type':
    "/** @param {import('./model.js').Cart} cart */\nexport function f(cart) { return cart; }",
  'literal and tuple types':
    "/** @param {'a' | 'b'} k @returns {[string, number]} */\nexport function f(k) { return [k, 1]; }",
  'callback type': '/** @param {(x: string) => void} cb */\nexport function f(cb) { cb("a"); }',
};

const READ_DIFFERENTLY = {
  'Object, which JavaScript reads as any':
    '/** @param {Object} o */\nexport function f(o) { return o; }',
  'a nullable type': '/** @param {?string} s */\nexport function f(s) { return s; }',
  'an optional parameter': '/** @param {string} [s] */\nexport function f(s) { return s; }',
  'a function type on a function':
    '/** @type {(x: string) => number} */\nexport function f(x) { return x.length; }',
  'a function type on a variable':
    '/** @type {(x: string) => number} */\nexport const f = (x) => x.length;',
  'a template': '/** @template T @param {T} t @returns {T} */\nexport function f(t) { return t; }',
  'nested parameter properties':
    '/** @param {object} options @param {string} options.a */\nexport function f(options) { return options.a; }',
  'a tag above a second declarator':
    '/** @param {string} a @returns {string} */\nexport const g = 1, f = (a) => a;',
  'a tag above two functions':
    '/** @param {string} a @returns {string} */\nexport const f = (a) => a, g = (a) => a;',
  'a type alias': '/** @typedef {{ a: string }} Shape */\nexport function f() { return 1; }',
};

describe.runIf(hasEngine)('scripts that declare types in documentation comments', () => {
  it.each(Object.entries(READ_ALIKE))('gives the Node facts on the engine for %s', (_, source) => {
    const root = projectWith(source);

    expect(handedBack(root)).toBeUndefined();
    expect(factsWith(root, 'required')).toEqual(withJavascriptOracle(() => factsOf(root)));
  });

  it.each(Object.entries(READ_DIFFERENTLY))(
    'hands the design check back to Node for %s',
    (_, source) => {
      const root = projectWith(source);

      expect(handedBack(root)).toMatch(
        /^(?:.*\/)?case\.js declares types in documentation comments that the two compilers read differently$/u,
      );
      expect(factsWith(root, 'required')).toEqual(withJavascriptOracle(() => factsOf(root)));
    },
  );
});
