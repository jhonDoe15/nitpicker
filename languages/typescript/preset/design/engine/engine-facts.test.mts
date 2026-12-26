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
  "export const KEY = 'parts';",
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
  'the result of a function that returns plain data in nested parameter properties': [
    'function measure(all) { return [{ size: all.length }]; }',
    '/** @param {object} o @param {ReturnType<measure>} o.sizes */',
    'export function f({ sizes }) { return sizes.map((one) => one.size); }',
  ].join('\n'),
  'a rest parameter': [
    '/** @param {...string} names */\nexport function f(...names) { return names; }',
    '/** @param {...number} sizes */\nexport const g = (...sizes) => sizes;',
  ].join('\n'),
  'a default callback that returns a literal':
    'export const f = (allow = () => false, { size = () => -1 }) => allow() || size();',
  'tags in the order of the parameters':
    '/** @param {object} options @param {string} ref */\nexport function f({ a }, ref) { return [a, ref]; }',
  'a member read from a prototype':
    'export class K { m() { return 1; } }\nexport const f = (k) => K.prototype.m.call(k);',
  'type definitions that name library types': [
    '/** @typedef {Partial<{ a: number }>} Some */\n/** @typedef {Map<string, number>} Sizes */',
    '/** @param {Some} some @param {Sizes} sizes */\nexport function f(some, sizes) { return [some, sizes]; }',
  ].join('\n'),
  'a member of a namespace that nothing declares':
    '/** @param {utils.Key} key */\nexport function f(key) { return key; }',
  'a name of a module that is not there': [
    "import { Gone } from './gone.js';",
    '/** @param {Gone} gone */\nexport function f(gone) { return gone; }',
  ].join('\n'),
  'members with documented modifiers': [
    'export class K {',
    '  /** @private */ parts = [];',
    '  /** @protected */ add() { this.parts.push(1); }',
    '  /** @override */ toJSON() { return this.parts; }',
    '}',
  ].join('\n'),
  'fields a constructor assigns over inherited ones': [
    'class Base { constructor() { this.parts = []; } }',
    'export class K extends Base { constructor() { super(); this.parts = [1]; this.name = 1; } }',
  ].join('\n'),
  'members that only refuse to run':
    'export class K {\n  go() { throw new Error(`go is not implemented`); }\n  run() { throw new NotImplementedError(); }\n  stop() { throw new Error("stopped"); }\n  end() { throw this.error; }\n}',
  'fields that are only assigned': [
    'export class K {',
    '  constructor(name) { this.name = name; this.parts = []; }',
    '  /** @returns {string[]} */',
    "  add() { this['extra'] = {}; this.parts.push('a'); return this.parts; }",
    '}',
  ].join('\n'),
};

const PLACES = {
  'a property':
    'export const all = { /** @type {(x: string) => number} */ size: (x) => x.length };',
  'a method':
    'export class K { /** @type {(x: string) => number} */ size(x) { return x.length; } }',
  'a cast':
    'export const size = /** @type {(x: string) => number} */ ((x) => x.length);\nexport const one = size("a");',
  'a returned function':
    'export function make() { /** @type {(x: string) => number} */\n  return (x) => x.length; }',
  'an assignment':
    '/** @type {(x: string) => number} */\nmake.size = (x) => x.length;\nexport function make() {}',
  'a caught error':
    'export function f() { try { f(); } catch (/** @type {Error} */ error) { return error; } }',
  'an inline variable': 'export function f() { let /** @type {string} */ a = ""; return a; }',
  'an inline parameter': 'export class K { add(/** @type {string} */ name) { this.name = name; } }',
};

const COMMENTS = 'declares types in documentation comments';
const FIELDS = 'gives a class members';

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
  'a constructor function in options with a default': [
    COMMENTS,
    '/** @param {object} o @param {new () => object} [o.make] */\nexport function f({ make } = {}) { return make; }',
  ],
  'a call signature in options with a default': [
    COMMENTS,
    '/** @param {object} o @param {{ (): void }} [o.done] */\nexport function f({ done } = {}) { done?.(); }',
  ],
  'an enum tag': [
    COMMENTS,
    '/** @enum {string} */\nexport const E = { A: "a" };\n/** @param {E} e */\nexport function f(e) { return e; }',
  ],
  'a type with a satisfies tag beside it': [
    COMMENTS,
    '/** @type {(x: string) => number} @satisfies {Function} */\nexport const f = (x) => x.length;',
  ],
  'a type alias of a library alias': [
    COMMENTS,
    '/** @typedef {(Record<string, string>)} H */\n/** @param {H} h */\nexport function f(h) { return h; }',
  ],
  'a type definition that names a generic alias of the library': [
    COMMENTS,
    '/** @typedef {PromiseSettledResult<string>} R */\n/** @param {R[]} r */\nexport function f(r) { return r; }',
  ],
  'more than one value for a parameter that is no rest parameter': [
    COMMENTS,
    '/** @param {...string} names */\nexport function f(names) { return names; }',
  ],
  'a list of objects defined with properties': [
    COMMENTS,
    '/** @typedef {Object[]} D\n * @property {string} a */\n/** @param {D} d */\nexport function f(d) { return d; }',
  ],
  'a function with more parameters than its type': [
    COMMENTS,
    '/** @type {(a: string) => number} */\nexport const f = (a, b) => a.length + b;',
  ],
  'a function with more parameters than its named type': [
    COMMENTS,
    '/** @typedef {(a: string) => number} H */\n/** @type {H} */\nexport const f = (a, b) => a.length + b;',
  ],
  'a nullable type beside another in a type definition': [
    COMMENTS,
    '/** @typedef {?string|number} D */\n/** @param {D} d */\nexport function f(d) { return d; }',
  ],
  'tags that do not line up with a destructured parameter': [
    COMMENTS,
    '/** @param {string} ref */\nexport function f({ a }, ref) { return [a, ref]; }',
  ],
  'a module named as a type': [
    COMMENTS,
    "/** @param {import('./model.js')} m */\nexport function f(m) { return m; }",
  ],
  'a parameter tag without a name': [
    COMMENTS,
    '/** @param {string} */\nexport function f(s) { return s; }',
  ],
  'a value named as a type': [
    COMMENTS,
    'const sizes = { a: 1 };\n/** @param {sizes} s */\nexport function f(s) { return s; }',
  ],
  'the result of a function that returns a project type in nested parameter properties': [
    COMMENTS,
    "import { Cart } from './model.js';\nfunction make() { return new Cart(); }\n/** @param {object} o @param {ReturnType<make>} o.cart */\nexport function f({ cart }) { return cart.lines(); }",
  ],
  'the result of a function named as a type': [
    COMMENTS,
    'function measure() { return { size: 1 }; }\n/** @param {ReturnType<measure>} m */\nexport function f(m) { return m; }',
  ],
  'the result of a function that returns a function in nested parameter properties': [
    COMMENTS,
    'function make() { return { go: () => 1 }; }\n/** @param {object} o @param {ReturnType<make>} o.made */\nexport function f({ made }) { return made.go(); }',
  ],
  'an imported value named as a type': [
    COMMENTS,
    "import { KEY } from './model.js';\n/** @param {KEY} k */\nexport function f(k) { return k; }",
  ],
  'a value of a namespace named as a type': [
    COMMENTS,
    "import * as model from './model.js';\n/** @param {model.KEY} k */\nexport function f(k) { return k; }",
  ],
  'a static field named as a type': [
    COMMENTS,
    'export class K { static size = 1; }\n/** @param {K.size} k */\nexport function f(k) { return k; }',
  ],
  'a value of a module named as a type': [
    COMMENTS,
    "/** @param {import('./model.js').KEY} k */\nexport function f(k) { return k; }",
  ],
  'a number that is no literal named as a type': [
    COMMENTS,
    '/** @param {Infinity} n */\nexport function f(n) { return n; }',
  ],
  'a value of an imported module': [
    COMMENTS,
    "/** @param {import('./model.js')['KEY']} k */\nexport function f(k) { return k; }",
  ],
  'a tag that names another parent': [
    COMMENTS,
    "import { Cart } from './model.js';\n/** @extends {Cart} */\nexport class K extends Missing { m() { return this.items; } }",
  ],
  'a default callback that returns a literal': [
    COMMENTS,
    'export const f = ({ allow = () => false } = {}) => allow();',
  ],
  'a default callback that returns a negative number': [
    COMMENTS,
    'export const f = ({ size = () => -1 } = {}) => size();',
  ],
  'a default callback with a block that returns a literal': [
    COMMENTS,
    "export function f({ name = function () { return 'a'; } } = {}) { return name(); }",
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
  'a field named by an imported constant': [
    FIELDS,
    "import { KEY } from './model.js';\nexport class K { m() { this[KEY] = []; } }",
  ],
  'a method that assigns an inherited field': [
    FIELDS,
    'class Base { constructor() { this.parts = 1; } }\nexport class K extends Base { m() { this.parts = []; } }',
  ],
  'a constructor function': [
    FIELDS,
    "import { Cart } from './model.js';\nfunction Store() { this.cart = new Cart(); }\nexport const read = () => new Store().cart.lines();",
  ],
  'a constructor function in an object': [
    FIELDS,
    'export const shop = { Store: function () { this.parts = []; } };',
  ],
  'a field assigned later in the constructor and in a method': [
    FIELDS,
    'export class K { constructor(load) { load(() => { this.parts = []; }); } m() { this.parts = 1; } }',
  ],
  'a prototype that is replaced': [
    FIELDS,
    'export function Store() {}\nStore.prototype = { size() { return 1; } };',
  ],
  'a class that extends a constructor function': [
    FIELDS,
    'const Base = function () { this.parts = []; };\nexport class K extends Base { m() { return this.parts; } }',
  ],
  'a field set to nothing': [
    FIELDS,
    'export class K { constructor() { this.parts = void 0; } m() { this.parts = []; } }',
  ],
  'a field that is only named': [
    FIELDS,
    'export class K { constructor(o) { this.o = "a" in o;\n/** @type {string} */ this.name; } }',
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

  it.each(Object.entries(PLACES))(
    'gives the Node facts on the engine for a type above %s',
    (_, source) => {
      const root = projectWith(source);

      expect(handedBack(root)).toBeUndefined();
      expect(factsWith(root, 'required')).toEqual(withJavascriptOracle(() => factsOf(root)));
    },
  );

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

  it.each([
    'const cart = require("./model.js");\nexport const c = cart;',
    'function f() {}\nmodule.exports = { f };',
    'function f() {}\nexports.f = f;',
  ])('hands a project with documented types and a CommonJS module back to Node: %s', (source) => {
    const root = projectWith(source);

    expect(String(handedBack(root)).split('/').at(-1)).toBe(
      'case.js is a CommonJS module in a project that declares types or fields the JavaScript way',
    );
    expect(factsWith(root, 'required')).toEqual(withJavascriptOracle(() => factsOf(root)));
  });

  it('hands object back to Node where implicit any is allowed', () => {
    const root = projectWith('/** @param {object} o */\nexport function f(o) { return o; }');
    vi.stubEnv(SWITCH, 'required');

    expect(
      String(fieldOf(engineDesignAnswerOf(root, { noImplicitAny: false }), 'handedBack'))
        .split('/')
        .at(-1),
    ).toBe(`case.js ${COMMENTS} that the two compilers read differently`);
  });

  it.each(['let cart;', 'let cart = null;', 'let cart = undefined;', 'const cart = [];'])(
    'hands a variable without a type back to Node where implicit any is allowed: %s',
    (declaration) => {
      const root = projectWith(`${declaration}\nexport const read = () => cart;`);
      vi.stubEnv(SWITCH, 'required');
      const answer = engineDesignAnswerOf(root, { noImplicitAny: false });

      expect(String(fieldOf(answer, 'handedBack')).split('/').at(-1)).toBe(
        'case.js has a variable without a type where implicit `any` is allowed',
      );
      expect(handedBack(root)).toBeUndefined();
    },
  );

  it.each([
    ['fields', 'export class K { constructor() { this.a = 1; } }', true],
    ['neither types nor fields', 'export class K { a = 1; }', false],
  ])('judges a CommonJS module beside a script with %s', (_, source, isHandedBack) => {
    const files = { 'src/a.js': source, 'src/b.js': 'exports.size = 1;' };
    const root = createProject({ files });
    roots.push(root);

    expect(handedBack(root) !== undefined).toBe(isHandedBack);
  });

  it('gives the refusals of a TypeScript class on the engine', () => {
    const source = [
      'export class Port {',
      '  send(): void { throw new Error("Not supported"); }',
      '  read(): void { throw new Error(`${this.name} is not yet implemented`); }',
      '  open(): void { throw new Error("unsupported"); }',
      '  close(): void { throw new Error("closed"); }',
      '  name = "";',
      '}',
    ].join('\n');
    const root = createProject({ files: { 'src/port.ts': source } });
    roots.push(root);
    const refusing = (facts: DesignFacts) =>
      facts.callables.filter((callable) => callable.refuses).map(({ id }) => id);

    vi.stubEnv(SWITCH, 'required');
    expect(refusing(factsViaEngine(root))).toEqual([
      'src/port.ts#Port.send',
      'src/port.ts#Port.read',
      'src/port.ts#Port.open',
    ]);
    expect(factsViaEngine(root)).toEqual(withJavascriptOracle(() => factsOf(root)));
  });
});
