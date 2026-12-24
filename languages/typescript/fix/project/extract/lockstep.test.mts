import type TypeScript from 'typescript';
import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { memoryExtract } from '../test-support/program-project.mts';
import { alignRegions } from './lockstep.mts';
import { descendants } from './syntax.mts';
import { eachSide } from './typed/extract-types.mts';
import { writesOf } from './writes.mts';

const ts = typescriptApi();
const PRELUDE = 'declare const o: any; declare const outer: any; declare const use: any;';

function lastOf(body: TypeScript.Node): TypeScript.FunctionLikeDeclaration {
  const last = descendants(body).findLast((node) => ts.isArrowFunction(node));
  if (last === undefined) {
    throw new TypeError('No arrow function');
  }
  return last;
}

function align(first: string, second: string, inner = false) {
  const heads = [`a(p: any, q: any) { ${first} }`, `b(p: any, q: any) { ${second} }`];
  const source = [PRELUDE, ...heads.map((unit) => `export function ${unit}`)].join('\n');
  const { env, units } = memoryExtract(source);
  const bodies = eachSide(units, (unit) => {
    if (unit.body === undefined) {
      throw new TypeError('No body');
    }
    return unit.body;
  });
  const writes = eachSide(units, (unit) => writesOf(unit, env.checker));
  const symbols = eachSide(writes, (list) => new Set(list.map(({ symbol }) => symbol)));
  const aligned = alignRegions([bodies], {
    ...env,
    typeHoles: false,
    units: inner ? eachSide(bodies, lastOf) : units,
    regions: bodies,
    written: symbols,
    regionWrites: symbols,
  });
  return aligned.declined ?? aligned.holes.map(({ kind }) => kind).join();
}

describe('alignRegions', () => {
  it.each([
    ['equal code', 'use(-p);', 'use(-p);', ''],
    ['differing literals', 'use(1);', 'use(2);', 'literal'],
    ['the same declarations', 'const a = 1; use(a);', 'const b = 1; use(b);', ''],
    ['equal typed code', 'let a: Box<string>;', 'let a: Box<string>;', ''],
  ])('aligns %s', (_name, first, second, holes) => {
    expect(align(first, second)).toBe(holes);
  });

  it('declines a name that means something else in each copy', () => {
    const body = 'const x = 1; use(() => 0); use(x);';
    expect(align(body, body, true)).toBe('a name means something else in each copy');
  });

  it.each([
    ['other operators', 'use(-p);', 'use(!p);', 'the copies use different operators'],
    [
      'other declarations',
      'const a = 1;',
      'let a = 1;',
      'the copies declare variables differently',
    ],
    [
      'another type',
      'let a: Box<string>;',
      'let a: Box<number>;',
      'the copies use different types',
    ],
    [
      'a local of the copy against one outside it',
      'const a = 1; use(a);',
      'const b = 1; use(q);',
      'one copy names a local of the copied code where the other names a local outside it',
    ],
    [
      'other shorthand names',
      'const a = 1; use({ a });',
      'const b = 1; use({ b });',
      'the copies use different property names',
    ],
    [
      'an inconsistent rename',
      'const a = 1, b = 2; use(a + b);',
      'const c = 1, d = 2; use(c + c);',
      'the copies rename a local inconsistently',
    ],
    [
      'other shorthand outer names',
      'use({ outer });',
      'use({ o });',
      'a differing name is not a value',
    ],
    [
      'a property name in another role',
      'const { x: a } = o;',
      'const { a = 1 } = o;',
      'the copies are shaped differently',
    ],
    [
      'another property',
      'use(o.a);',
      'use(o.b);',
      'the copies use different property or label names',
    ],
    [
      'a local against an outer value',
      'const a = 1; use(a);',
      'const b = 1; use(outer);',
      'one copy names a local where the other names an outer value',
    ],
  ])('declines %s', (_name, first, second, problem) => {
    expect(align(first, second)).toBe(problem);
  });
});
