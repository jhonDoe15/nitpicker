import {
  METHOD_ALIAS_RULE,
  REVIEW_TOOL,
} from '../../../../../catalog/kotlin/rules/review-rule-names.mts';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../../../core/diff/git/test-support/git-repository.mts';
import { compareFindings } from '../../../../../../../core/diff/comparison/compare.mts';
import { withoutGeneratedSources } from '../../../../generated/generated-sources.mts';
import { fieldOf, listOf } from '../../../../../../../shared/values/readers.mts';
import type { ClassFact, FunctionFact, RuleFinding } from '../../test-support/facts.mts';
import { routed, routeOf, run, summary } from '../../test-support/facts.mts';
import type { Loose } from '../../test-support/loose-facts.mts';
import { argument, file, fn, klass, parameter } from '../../test-support/loose-facts.mts';
import { forward, params } from './test-support/forwarding-support.mts';
import { methodAliasFindings } from './method-aliases.mts';

const { temporaryRoot } = useGitFixtures();

const sum = (overrides: Loose = {}) =>
  fn('sum', { owner: 'Cart', parameters: params('items'), returnType: 'Int', ...overrides });
const total = (overrides: Loose = {}) =>
  fn('total', {
    line: 5,
    owner: 'Cart',
    parameters: params('items'),
    returnType: 'Int',
    forward: forward('sum', ['items']),
    ...overrides,
  });
const cart = klass('Cart');
const withoutGenerated: (findings: RuleFinding[], root: string) => RuleFinding[] =
  withoutGeneratedSources;

const findingsFor = (
  functions: FunctionFact[],
  classes: ClassFact[] = [cart],
  overrides: Loose = {},
) => run(methodAliasFindings, [file({ functions, classes, ...overrides })]);

describe('method alias in Kotlin', () => {
  it('reports a member that only passes its parameters to another member of its class', () => {
    const findings = findingsFor([sum(), total()]);

    expect(summary(findings)).toEqual([`${METHOD_ALIAS_RULE} Cart.total 5`]);
    expect(findings[0]?.tool).toBe(REVIEW_TOOL);
    expect(findings[0]?.message).toBe(
      routed(
        'This method only passes its parameters, in order, to another method of the same class. Call that method directly and delete the alias.',
        METHOD_ALIAS_RULE,
      ),
    );
    expect(routeOf(findings[0]?.message ?? '')).toBe(
      'If this is intended, add {"rule":"pmd/ForwardingMethodAlias","paths":["src/main/kotlin/demo/Sample.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it.each<[string, Loose]>([
    ['an explicit this receiver', { forward: forward('sum', ['items'], { qualifier: 'this' }) }],
    ['a target declared before it', { line: 1 }],
    [
      'a named argument',
      {
        forward: {
          ...forward('sum', ['items']),
          arguments: [argument('items', { name: 'items' })],
        },
      },
    ],
    ['a suspend pair', { modifiers: ['suspend'] }],
  ])('reports %s', (_name, overrides) => {
    const target = overrides['modifiers'] === undefined ? sum() : sum({ modifiers: ['suspend'] });

    expect(summary(findingsFor([total(overrides), target]))).toEqual([
      `${METHOD_ALIAS_RULE} Cart.total ${String(typeof overrides['line'] === 'number' ? overrides['line'] : 5)}`,
    ]);
  });

  it('reports a member of an enum and an object that calls through this', () => {
    const enumeration = klass('Cart', { kind: 'enum' });
    const registry = klass('Cart', { kind: 'object' });
    const through = { forward: forward('sum', ['items'], { qualifier: 'this' }) };

    expect(summary(findingsFor([sum(), total()], [enumeration]))).toHaveLength(1);
    expect(summary(findingsFor([sum(), total(through)], [registry]))).toHaveLength(1);
  });

  it.each([
    [
      'arguments in another order',
      { parameters: params('a', 'b'), forward: forward('sum', ['b', 'a']) },
    ],
    ['an extra argument', { forward: forward('sum', ['items', '1']) }],
    ['a changed argument', { forward: forward('sum', ['items.size']) }],
    ['a call on another instance', { forward: forward('sum', ['items'], { qualifier: 'other' }) }],
    ['a call to itself', { forward: forward('total', ['items']) }],
    ['a call to a function outside the class', { forward: forward('missing', ['items']) }],
    ['a factory named of', { name: 'of' }],
    ['a factory named from', { name: 'from' }],
    ['a default parameter', { parameters: [parameter('items', 'Int', { default: true })] }],
    ['a vararg parameter', { parameters: [parameter('items', 'Int', { vararg: true })] }],
    ['a type parameter', { typeParameters: true }],
    ['a deprecated alias', { annotations: ['Deprecated'] }],
    ['an annotation', { annotations: ['JvmName'] }],
    ['an override', { modifiers: ['override'] }],
    ['an operator', { modifiers: ['operator'] }],
    ['an infix function', { modifiers: ['infix'] }],
    ['an open member', { modifiers: ['open'] }],
    ['an inline member', { modifiers: ['inline'] }],
    ['an extension receiver', { receiver: 'String' }],
    ['a call with type arguments', { forward: forward('sum', ['items'], { typeArguments: true }) }],
    ['a suspend alias of a plain target', { modifiers: ['suspend'] }],
    ['a different return type', { returnType: 'Long' }],
    [
      'an annotated parameter',
      { parameters: [parameter('items', 'Int', { annotations: ['Named'] })] },
    ],
    ['a block body without a return type over a typed target', { returnType: undefined }],
    ['no parameters', { parameters: [], forward: forward('sum', []) }],
    ['no body call', { forward: undefined }],
    ['a local function', { local: true }],
  ])('allows %s', (_name, overrides) => {
    expect(findingsFor([sum(), total(overrides)])).toEqual([]);
  });

  it('allows a target with other parameter types, a receiver, type parameters or overloads', () => {
    const other = sum({ parameters: [parameter('items', 'Long')] });

    expect(findingsFor([total(), other])).toEqual([]);
    expect(findingsFor([total(), sum({ receiver: 'String' })])).toEqual([]);
    expect(findingsFor([total(), sum({ typeParameters: true })])).toEqual([]);
    expect(findingsFor([total(), sum(), sum({ parameters: params('items', 'more') })])).toEqual([]);
    expect(findingsFor([total(), total({ line: 9 }), sum()])).toEqual([]);
  });

  it('allows a function outside a class, in an interface, a local class or an object calling implicitly', () => {
    const topLevel = [total({ owner: '' }), sum({ owner: '' })];

    expect(findingsFor(topLevel, [])).toEqual([]);
    expect(findingsFor([sum(), total()], [klass('Cart', { kind: 'interface' })])).toEqual([]);
    expect(findingsFor([sum(), total()], [klass('Cart', { local: true })])).toEqual([]);
    expect(findingsFor([sum(), total()], [klass('Cart', { kind: 'object' })])).toEqual([]);
    expect(findingsFor([sum(), total()], [klass('Cart', { kind: 'companion' })])).toEqual([]);
  });

  it('compares the result type of an expression body with the target', () => {
    const inferred = { returnType: undefined, expressionBody: true };

    expect(summary(findingsFor([sum(), total(inferred)]))).toEqual([
      `${METHOD_ALIAS_RULE} Cart.total 5`,
    ]);
    expect(summary(findingsFor([sum(inferred), total(inferred)]))).toEqual([
      `${METHOD_ALIAS_RULE} Cart.total 5`,
    ]);
    expect(findingsFor([sum(inferred), total()])).toEqual([]);
    expect(
      findingsFor([sum({ returnType: undefined }), total({ returnType: undefined })]),
    ).toHaveLength(1);
    expect(findingsFor([sum(), total({ returnType: undefined })])).toEqual([]);
    expect(
      findingsFor([sum({ returnType: 'Unit' }), total({ returnType: undefined })]),
    ).toHaveLength(1);
  });

  it('allows a target with vararg or default parameters, an inline or an abstract target', () => {
    const vararg = sum({ parameters: [parameter('items', 'Int', { vararg: true })] });
    const defaulted = sum({ parameters: [parameter('items', 'Int', { default: true })] });

    expect(findingsFor([total(), vararg])).toEqual([]);
    expect(findingsFor([total(), defaulted])).toEqual([]);
    expect(findingsFor([total(), sum({ modifiers: ['inline'] })])).toEqual([]);
    expect(findingsFor([total(), sum({ modifiers: ['abstract'] })])).toEqual([]);
  });

  it('reports only the later of two aliases of each other', () => {
    const size = total({ name: 'size', line: 9, forward: forward('total', ['items']) });

    expect(summary(findingsFor([total({ forward: forward('size', ['items']) }), size]))).toEqual([
      `${METHOD_ALIAS_RULE} Cart.size 9`,
    ]);
  });

  it('asks to rename a less visible target and otherwise to call it directly', () => {
    const message = (overrides: Loose) => findingsFor([sum(overrides), total()])[0]?.message;
    const rename = routed(
      "This method only passes its parameters, in order, to a less visible method of the same class. Rename that method to this method's name and delete the alias.",
      METHOD_ALIAS_RULE,
    );
    const direct = routed(
      'This method only passes its parameters, in order, to another method of the same class. Call that method directly and delete the alias.',
      METHOD_ALIAS_RULE,
    );

    expect([
      message({ visibility: 'private' }),
      message({ visibility: 'internal' }),
      message({ modifiers: ['protected'] }),
      message({ visibility: 'public' }),
      findingsFor([sum({ visibility: 'private' }), total({ visibility: 'private' })])[0]?.message,
    ]).toEqual([rename, rename, rename, direct, direct]);
  });

  it('allows a target that lives in another class with the same method name', () => {
    expect(findingsFor([total(), sum({ owner: 'Basket' })], [cart, klass('Basket')])).toEqual([]);
  });

  it('ignores test sources', () => {
    expect(
      run(methodAliasFindings, [
        file({
          file: 'src/test/kotlin/demo/CartTest.kt',
          test: true,
          functions: [sum(), total()],
          classes: [cart],
        }),
      ]),
    ).toEqual([]);
  });
});

describe('method alias identity and generated sources', () => {
  const identitiesFor = (line: number) =>
    findingsFor([sum({ line: 1 }), total({ line })]).map(({ identity }) => identity);

  it('keeps the identity when the alias moves to another line', () => {
    expect(identitiesFor(5)).toEqual(identitiesFor(40));
  });

  it('keeps the finding baselined when lines move and reports a second alias as new', () => {
    const base = findingsFor([sum(), total({ line: 5 })]);
    const head = findingsFor([
      sum(),
      total({ line: 12 }),
      sum({ name: 'count' }),
      total({ name: 'size', line: 20, forward: forward('count', ['items']) }),
    ]);
    const result: unknown = Reflect.apply(compareFindings, undefined, [
      { baseFindings: base, headFindings: head },
    ]);

    expect(listOf(fieldOf(result, 'newFindings')).map((entry) => fieldOf(entry, 'symbol'))).toEqual(
      ['Cart.size'],
    );
    expect(
      listOf(fieldOf(result, 'unchangedFindings')).map((entry) => fieldOf(entry, 'symbol')),
    ).toEqual(['Cart.total']);
  });

  it('drops findings in generated sources with the other findings of the Kotlin preset', () => {
    const root = temporaryRoot('nitpicker-kotlin-alias-');
    const generated = 'build/generated/ksp/main/kotlin/demo/Cart.kt';
    const header = 'src/main/kotlin/demo/Header.kt';
    const handWritten = 'src/main/kotlin/demo/Hand.kt';
    const sources: [string, string][] = [
      [generated, 'package demo\n'],
      [header, '// Code generated by Wire protocol buffer compiler, do not edit.\npackage demo\n'],
      [handWritten, 'package demo\n'],
    ];
    for (const [name, text] of sources) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), text);
    }
    const facts = [generated, header, handWritten].map((name) =>
      file({ file: name, functions: [sum(), total()], classes: [cart] }),
    );
    const findings = run(methodAliasFindings, facts);

    expect(findings).toHaveLength(3);
    expect(withoutGenerated(findings, root).map(({ path: found }) => found)).toEqual([handWritten]);
  });
});

describe('method alias facts without annotations', () => {
  it('reports an alias recorded without an annotation list', () => {
    const findings = findingsFor([sum(), total({ annotations: undefined })]);

    expect(summary(findings)).toEqual([`${METHOD_ALIAS_RULE} Cart.total 5`]);
  });
});
