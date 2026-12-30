import { describe, expect, it } from 'vitest';
import type { DesignFacts } from '../design-types.mts';
import { engineProjects, hasEngine, MODEL } from '../test-support/engine-projects.mts';

const { bothFacts } = engineProjects();

const READ_ALIKE = {
  'a function with more parameters than its type':
    '/** @type {(a: string) => number} */\nexport const f = (a, b) => a.length + b;',
  'a field assigned later in the constructor and in a method':
    'export class K { constructor(load) { load(() => { this.parts = []; }); } m() { this.parts = 1; } }',
  'a prototype that is replaced':
    'export function Store() {}\nStore.prototype = { size() { return 1; } };',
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
  'a function': '/** @type {(x: string) => number} */\nexport function f(x) { return x.length; }',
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

describe.runIf(hasEngine(process.env))(
  'scripts that declare types in documentation comments',
  () => {
    it.each(Object.entries(READ_ALIKE))(
      'gives the Node facts on the engine for %s',
      (_, source) => {
        const { engine, node } = bothFacts({ 'src/model.js': MODEL, 'src/case.js': source });

        expect(engine).toEqual(node);
      },
    );

    it.each(Object.entries(PLACES))(
      'gives the Node facts on the engine for a type above %s',
      (_, source) => {
        const { engine, node } = bothFacts({ 'src/model.js': MODEL, 'src/case.js': source });

        expect(engine).toEqual(node);
      },
    );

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
      const refusing = (facts: DesignFacts) =>
        facts.callables.filter((callable) => callable.refuses).map(({ id }) => id);
      const { engine, node } = bothFacts({ 'src/port.ts': source });

      expect(refusing(engine)).toEqual([
        'src/port.ts#Port.send',
        'src/port.ts#Port.read',
        'src/port.ts#Port.open',
      ]);
      expect(engine).toEqual(node);
    });

    it('counts no method as decided state on the engine, also one named like a field', () => {
      const { engine, node } = bothFacts({
        'src/job.ts': [
          'export class Job {',
          '  tries = 0;',
          '  get late(): boolean { return this.tries > 3; }',
          '  active(): boolean { return this.tries > 0; }',
          '}',
          'export class Switch { active = false; late = false; }',
        ].join('\n'),
        'src/run.ts': [
          "import type { Job } from './job.ts';",
          'export function run(job: Job): number {',
          '  return job.active() && job.late && job.tries < 3 ? 1 : 0;',
          '}',
        ].join('\n'),
      });
      const reads = engine.callables.flatMap((callable) => callable.reads ?? []);

      expect(reads.map(({ fields, decided }) => ({ fields, decided }))).toEqual([
        { fields: ['active', 'late', 'tries'], decided: ['late', 'tries'] },
      ]);
      expect(engine).toEqual(node);
    });
  },
);
