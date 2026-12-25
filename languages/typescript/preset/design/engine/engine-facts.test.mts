import { withJavascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { nativeCompilerPath } from '../../../adapters/typed-engine/compiler-binary.mts';
import type { DesignFacts } from '../design-types.mts';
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
  'Object, which JavaScript reads as any':
    '/** @param {Object} o */\nexport function f(o) { return o; }',
  'object, where implicit any is an error':
    '/** @param {object} o */\nexport function f(o) { return o; }',
  'nullable types':
    '/** @param {?string} s @param {number?} n */\nexport function f(s, n) { return s ?? n; }',
  'an optional parameter': '/** @param {string} [s] */\nexport function f(s) { return s; }',
  'a function type on a variable':
    '/** @type {(x: string) => number} */\nexport const f = (x) => x.length;',
  'a call signature on a variable':
    '/** @type {{ (x: string): number }} */\nexport const f = function (x) { return x.length; };',
  'a function type on a default export':
    '/** @type {(x: string) => number} */\nexport default (x) => x.length;',
  'a named function type on a variable':
    '/** @type {MutationCallback} */\nexport const f = (records) => { records.at(0); };',
  'a template': '/** @template T @param {T} t @returns {T} */\nexport function f(t) { return t; }',
  'nested parameter properties':
    '/** @param {object} options @param {string} options.a */\nexport function f(options) { return options.a; }',
  'nested generic parameter properties':
    '/** @param {object} options @param {Map<string, string>} options.a */\nexport function f(options) { return options.a; }',
  'a type alias': [
    "import { Cart } from './model.js';",
    '/** @typedef {{ cart: Cart, name?: string }} Shape */',
    '/** @param {Shape} shape */',
    'export function f(shape) { return shape.cart.lines(); }',
  ].join('\n'),
  'parameter tags above a property that is no function':
    'export const props = {\n  /** @param {object} event @param {string} [reason] */\n  onChange: String,\n};',
  'fields that are only assigned': [
    'export class K {',
    '  constructor(name) { this.name = name; this.parts = []; /** @type {string} */ this.label; }',
    '  /** @returns {string[]} */',
    "  add() { this['extra'] = {}; this.parts.push('a'); return this.parts; }",
    '}',
  ].join('\n'),
};

const COMMENTS = 'declares types in documentation comments';
const FIELDS = 'gives a class fields';

const READ_DIFFERENTLY = {
  'a function type on a function': [
    COMMENTS,
    '/** @type {(x: string) => number} */\nexport function f(x) { return x.length; }',
  ],
  'a tag above a second declarator': [
    COMMENTS,
    '/** @param {string} a @returns {string} */\nexport const g = 1, f = (a) => a;',
  ],
  'a tag above two functions': [
    COMMENTS,
    '/** @param {string} a @returns {string} */\nexport const f = (a) => a, g = (a) => a;',
  ],
  'a Closure function type': [
    COMMENTS,
    '/** @param {function(string): number} f */\nexport function g(f) { return f("a"); }',
  ],
  'an Object with type arguments': [
    COMMENTS,
    '/** @param {Object<string, number>} o */\nexport function f(o) { return o; }',
  ],
  'NaN as a type': [COMMENTS, '/** @param {NaN} n */\nexport function f(n) { return n; }'],
  'a repeated parameter type': [
    COMMENTS,
    '/** @param {...string} s */\nexport function f(s) { return s; }',
  ],
  'a unique symbol': [COMMENTS, '/** @param {unique symbol} s */\nexport const f = (s) => s;'],
  'text after a type': [
    COMMENTS,
    '/** @param {string @x} s */\nexport function f(s) { return s; }',
  ],
  'an optional function in options with a default': [
    COMMENTS,
    '/** @param {object} o @param {() => void} [o.done] */\nexport function f({ done } = {}) { done?.(); }',
  ],
  'an optional function in options of a callback': [
    COMMENTS,
    'export const all = [{}].map(/** @param {object} o @param {(() => void)} [o.done] */ ({ done }) => { done?.(); });',
  ],
  'a field set through another name for this': [
    FIELDS,
    'export class K { constructor() { const self = this; self.parts = []; } }',
  ],
  'a field named by a constant': [
    FIELDS,
    "const KEY = 'parts';\nexport class K { constructor() { this[KEY] = []; } }",
  ],
  'a field named by a symbol': [
    FIELDS,
    'export class K { constructor() { this[Symbol.iterator] = []; } }',
  ],
  'a member put on the prototype of a class': [FIELDS, 'export class K {}\nK.prototype.parts = 1;'],
  'a member put on the prototype of a parent': [
    FIELDS,
    "export function Base() {}\nBase['prototype'].parts = 1;\nexport class K extends Base {}",
  ],
} as const;

describe.runIf(hasEngine)('scripts that declare types in documentation comments', () => {
  it.each(Object.entries(READ_ALIKE))('gives the Node facts on the engine for %s', (_, source) => {
    const root = projectWith(source);

    expect(handedBack(root)).toBeUndefined();
    expect(factsWith(root, 'required')).toEqual(withJavascriptOracle(() => factsOf(root)));
  });

  it.each(Object.entries(READ_DIFFERENTLY))(
    'hands the design check back to Node for %s',
    (_, [reason, source]) => {
      const root = projectWith(source);

      expect(String(handedBack(root)).split('/').at(-1)).toBe(
        `case.js ${reason} that the two compilers read differently`,
      );
      expect(factsWith(root, 'required')).toEqual(withJavascriptOracle(() => factsOf(root)));
    },
  );

  it('hands object back to Node where implicit any is allowed', () => {
    const root = projectWith('/** @param {object} o */\nexport function f(o) { return o; }');
    vi.stubEnv(SWITCH, 'required');

    expect(
      String(fieldOf(engineDesignAnswerOf(root, { noImplicitAny: false }), 'handedBack'))
        .split('/')
        .at(-1),
    ).toBe(`case.js ${COMMENTS} that the two compilers read differently`);
  });

  it('gives the refusals of a TypeScript class on the engine', () => {
    const source = 'export class Port { send(): void { throw new Error("not supported"); } }';
    const root = createProject({ files: { 'src/port.ts': source } });
    roots.push(root);
    const refusing = (facts: DesignFacts) =>
      facts.callables.filter((callable) => callable.refuses).map(({ id }) => id);

    vi.stubEnv(SWITCH, 'required');
    expect(refusing(factsViaEngine(root))).toEqual(['src/port.ts#Port.send']);
  });
});
