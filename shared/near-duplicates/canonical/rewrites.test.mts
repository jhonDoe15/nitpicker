import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../test-support/javascript.mts';
import { verdictOf } from '../test-support/prove.mts';
import { NONE, make, present } from '../tree/nodes.mts';
import { KEY_MODES } from '../tree/keys.mts';
import type { TreeNode } from '../tree/tree-types.mts';
import {
  booleanOf,
  callOf,
  identifier,
  lambdaOver,
  memberOf,
  outline,
} from '../test-support/trees.mts';
import { MAX_ROUNDS, canonicalTree } from './canonical.mts';
import { collapsedNegation, libraryMatch, loopMatch } from './library.mts';
import { EXPRESSION_KIND, asReference, sameReference } from './library/references.mts';
import { rewriteExpression } from './expressions.mts';
import { rewriteStatements } from './statements.mts';
import { accessesOf } from './effects.mts';

const TAIL = `
  const report = format(total, 'summary', options.width);
  audit.record(report, total, options.user);
  return report;`;

function pair(first: string, second: string): string {
  return [
    `function first(items, options, limit) {${first}${TAIL}\n}`,
    `function second(items, options, limit) {${second}${TAIL}\n}`,
  ].join('\n');
}

const SPLIT_GUARDS = `
  if (items === null) { return null; }
  if (options === null) { return null; }
  let total = 0; total = consume(items);`;

const JOINED_GUARDS = `
  if (options === null || items === null) { return null; }
  let total = 0; total = consume(items);`;

const RETURN_FORMS = [
  `if (options.strict) { return check(items, 'strict'); } return check(items, 'loose');`,
  `if (options.strict) { return check(items, 'strict'); } else { return check(items, 'loose'); }`,
  `return options.strict ? check(items, 'strict') : check(items, 'loose');`,
  `if (!options.strict) { return check(items, 'loose'); } else { return check(items, 'strict'); }`,
];

const RETURN_PREFIX = [
  'const total = measure(items, options.width, options.height);',
  'audit.record(total, items, options);',
].join(' ');

function returnPair(form: string): string {
  return [
    `function first(items, options) { ${RETURN_PREFIX} ${String(RETURN_FORMS[0])} }`,
    `function second(items, options) { ${RETURN_PREFIX} ${form} }`,
  ].join('\n');
}

describe('canonical rewrites before alignment', () => {
  it.each([
    [
      'an independent statement moved',
      `const max = 10; const step = 2; let total = 0; total = consume(items, max, step);`,
      `const step = 2; const max = 10; let total = 0; total = consume(items, max, step);`,
    ],
    [
      'nested ifs merged into one condition',
      `let total = 0; if (items.length > 0) { if (options.enabled) { total = consume(items); } }`,
      `let total = 0; if (items.length > 0 && options.enabled) { total = consume(items); }`,
    ],
    ['split guards that return the same value, in either order', SPLIT_GUARDS, JOINED_GUARDS],
    [
      'a for loop and a while loop with the same init, condition and step',
      `let total = 0; for (let i = 0; i < items.length; i++) { total = total + weigh(items[i]); }`,
      `let total = 0; let i = 0; while (i < items.length) { total = total + weigh(items[i]); i++; }`,
    ],
    [
      'an if-else assignment and a ternary assignment',
      `let total; if (options.strict) { total = weigh(items, 2); } else { total = weigh(items, 1); }`,
      `let total = options.strict ? weigh(items, 2) : weigh(items, 1);`,
    ],
    [
      'side-effect-free commutative operands written in the other order',
      `let total = 0; if (items === limit && options) { total = consume(items, limit); }`,
      `let total = 0; if (options && limit === items) { total = consume(items, limit); }`,
    ],
  ])('proves %s as one form', (_, first, second) => {
    expect(verdictOf(pair(first, second))).toBe('same');
  });

  it.each([
    [
      'a statement in place when a later one reads what it writes',
      `let total = 0; const base = total + 1; total = consume(items, base);`,
      `const base = total + 1; let total = 0; total = consume(items, base);`,
    ],
    [
      'a declaration in place across a call when a lambda captures the name',
      `let total = 0; const seen = 1; run(() => seen); total = consume(items, seen);`,
      `let total = 0; run(() => seen); const seen = 1; total = consume(items, seen);`,
    ],
    [
      'two guards with different results apart',
      `if (items === null) { return null; } if (options === null) { return []; } let total = 0;`,
      `if (options === null) { return []; } if (items === null) { return null; } let total = 0;`,
    ],
    [
      'a for loop whose body continues apart, because the step would be skipped',
      [
        'let total = 0;',
        'for (let i = 0; i < items.length; i++) { if (skip(i)) { continue; } total = weigh(i); }',
      ].join(' '),
      [
        'let total = 0; let i = 0;',
        'while (i < items.length) { if (skip(i)) { continue; } total = weigh(i); i++; }',
      ].join(' '),
    ],
    [
      'the first operand of a logical chain',
      `let total = 0; if (ready && options.enabled) { total = consume(items); }`,
      `let total = 0; if (options.enabled) { total = consume(items); }`,
    ],
    [
      'a for loop whose closures capture the loop variable apart from a while loop',
      `let total = 0; for (let i = 0; i < items.length; i++) { total = keep(() => i); }`,
      `let total = 0; let i = 0; while (i < items.length) { total = keep(() => i); i++; }`,
    ],
    [
      'a declaration in place across a destructuring write of what it reads',
      `let total = 0; [limit, items] = [items, limit]; const max = limit + 1; total = consume(max);`,
      `let total = 0; const max = limit + 1; [limit, items] = [items, limit]; total = consume(max);`,
    ],
    [
      'operands with calls in their written order',
      `let total = 0; if (ready(items) && options.enabled) { total = consume(items); }`,
      `let total = 0; if (options.enabled && ready(items)) { total = consume(items); }`,
    ],
  ])('keeps %s', (_, first, second) => {
    expect(verdictOf(pair(first, second))).not.toBe('same');
  });

  it.each(RETURN_FORMS.slice(1))('proves the return form %s like an if-return', (form) => {
    expect(verdictOf(returnPair(form))).toBe('same');
  });

  it('puts numeric sums in order only when the producer marks them as numeric', () => {
    const first = `let total = 0; let size = 0; size = count + offset; total = consume(items, size);`;
    const second = `let total = 0; let size = 0; size = offset + count; total = consume(items, size);`;

    expect([
      verdictOf(pair(first, second), { commutes: true }),
      verdictOf(pair(first, second)),
    ]).toEqual(['same', 'parameterizable']);
  });
});

const ITEMS = identifier('items');
const OK = identifier('ok');
const X = identifier('x', 'bound');
const CHECK = identifier('Check');
const METHOD_REFERENCE = 'method_reference:Check::ok';
const REFERENCE_LAMBDA =
  'lambda(parameters(parameter(none,name:it)),block(return(call(member:ok(name:Check),name:it))))';
const ANY = 'expression:any';

function lambdaOutline(body: string, parameter = 'x'): string {
  return `lambda(parameters(parameter(none,name:${parameter})),block(return(${body})))`;
}

function reference(value: string | undefined): TreeNode {
  return make(EXPRESSION_KIND, [], value === undefined ? {} : { value });
}

function matchOutline(iterable: string, body: string): string {
  return `${ANY}(${iterable},${lambdaOutline(body)})`;
}

function someOver(receiver: TreeNode): TreeNode {
  return callOf(memberOf(receiver, 'some'), lambdaOver('x', OK));
}

describe('library matches written as one canonical form', () => {
  it.each([
    ['every over a negated test', 'every', make('unary', [OK], { value: '!' }), 'name:ok', true],
    [
      'every over another unary',
      'every',
      make('unary', [OK], { value: '-' }),
      'unary:!(unary:-(name:ok))',
      true,
    ],
    ['all over a plain test', 'all', OK, 'unary:!(name:ok)', true],
    ['none over a plain test', 'none', OK, 'name:ok', true],
    ['some over a plain test', 'some', OK, 'name:ok', false],
  ])('turns %s into a negated or plain any', (_, method, body, tested, negates) => {
    const found = libraryMatch(callOf(memberOf(ITEMS, method), lambdaOver('x', body)));
    const expected = matchOutline('name:items', tested);

    expect(outline(found)).toBe(negates ? `unary:!(${expected})` : expected);
  });

  it.each([
    ['a stream of a collection', callOf(memberOf(ITEMS, 'stream')), 'name:items'],
    ['a stream of an array', callOf(memberOf(CHECK, 'stream'), ITEMS), 'name:items'],
    [
      'the characters of a string',
      callOf(memberOf(ITEMS, 'chars')),
      'expression:characters(name:items)',
    ],
    [
      'the character array of a string',
      callOf(memberOf(ITEMS, 'toCharArray')),
      'expression:characters(name:items)',
    ],
    [
      'a stream of two arguments',
      callOf(memberOf(ITEMS, 'stream'), OK, CHECK),
      'call(member:stream(name:items),name:ok,name:Check)',
    ],
    [
      'characters of an argument',
      callOf(memberOf(ITEMS, 'chars'), OK),
      'call(member:chars(name:items),name:ok)',
    ],
    ['another method call', callOf(memberOf(ITEMS, 'filter')), 'call(member:filter(name:items))'],
    ['a call of a name', callOf(identifier('get')), 'call(name:get)'],
    ['a call without a callee', make('call'), 'call'],
    ['a plain value', ITEMS, 'name:items'],
  ])('reads the iterable of %s', (_, receiver, iterable) => {
    expect(outline(libraryMatch(someOver(receiver)))).toBe(matchOutline(iterable, 'name:ok'));
  });

  it('turns a method reference passed as the test into a call of the implicit parameter', () => {
    const found = libraryMatch(callOf(memberOf(ITEMS, 'anyMatch'), reference(METHOD_REFERENCE)));

    expect(outline(found)).toBe(`${ANY}(name:items,${REFERENCE_LAMBDA})`);
  });

  it.each([
    ['text that is no method reference', reference('other')],
    ['an expression without text', reference(undefined)],
  ])('leaves %s as it is', (_, test) => {
    expect(libraryMatch(callOf(memberOf(ITEMS, 'anyMatch'), test))).toBe(undefined);
  });
});

describe('method references', () => {
  it('writes a lambda that only calls a static method as a reference', () => {
    const call = callOf(memberOf(CHECK, 'ok'), X);

    expect(outline(asReference(lambdaOver('x', call)))).toBe('expression:reference:Check::ok');
  });

  it('swaps the branches of a conditional whose test is negated', () => {
    const negated = make('unary', [X], { value: '!' });

    expect(
      outline(rewriteExpression(make('conditional', [negated, ITEMS, CHECK]), KEY_MODES.exact)),
    ).toBe('conditional(name:x,name:Check,name:items)');
  });

  it('keeps the source text of the lambda it replaces', () => {
    const lambda = lambdaOver('x', callOf(memberOf(CHECK, 'ok'), X));

    expect(asReference({ ...lambda, text: 'x -> Check.ok(x)' })?.text).toBe('x -> Check.ok(x)');
  });

  it('names an owner by its value when it has no text', () => {
    const owner = make('name', [], { binding: 'free', value: 'Check' });
    const call = callOf(memberOf(owner, 'ok'), X);

    expect(outline(asReference(lambdaOver('x', call)))).toBe('expression:reference:Check::ok');
  });

  it.each([
    ['a plain name', ITEMS],
    ['a body that is no call', X],
    ['a call without an argument', callOf(identifier('ok'))],
    ['a call of a plain name', callOf(identifier('ok'), X)],
    ['a call on a bound owner', callOf(memberOf(identifier('Check', 'bound'), 'ok'), X)],
    ['a call on a computed owner', callOf(memberOf(callOf(identifier('make')), 'ok'), X)],
    ['an argument that is no name', callOf(memberOf(CHECK, 'ok'), booleanOf('true'))],
    ['an argument that is a free name', callOf(memberOf(CHECK, 'ok'), identifier('x'))],
    [
      'an argument that is another parameter',
      callOf(memberOf(CHECK, 'ok'), identifier('y', 'bound')),
    ],
  ])('keeps %s as it is', (_, body) => {
    const node = body === ITEMS ? body : lambdaOver('x', body);

    expect(asReference(node)).toBe(undefined);
  });

  it('writes every spelling of one reference the same way', () => {
    expect([
      outline(sameReference(reference(METHOD_REFERENCE))),
      sameReference(reference('reference:Check::ok')),
      sameReference(reference('other')),
      sameReference(reference(undefined)),
      sameReference(ITEMS),
    ]).toEqual(['expression:reference:Check::ok', undefined, undefined, undefined, undefined]);
  });
});

function loopOver(statement: TreeNode): TreeNode {
  return make('foreach', [NONE, X, ITEMS, make('block', [statement])]);
}

function returning(value: 'true' | 'false'): TreeNode {
  return make('block', [make('return', [booleanOf(value)])]);
}

function guarded(then: TreeNode, otherwise: TreeNode = NONE): TreeNode {
  return loopOver(make('if', [OK, then, otherwise]));
}

function returned(value: 'true' | 'false'): TreeNode {
  return make('return', [booleanOf(value)]);
}

describe('a loop that searches and then returns a flag', () => {
  const FOUND = matchOutline('name:items', 'name:ok');

  it.each([
    ['returns true on a hit', guarded(returning('true')), returned('false'), `return(${FOUND})`],
    [
      'returns false on a hit',
      guarded(returning('false')),
      returned('true'),
      `return(unary:!(${FOUND}))`,
    ],
  ])('becomes one return when it %s', (_, loop, next, expected) => {
    expect(outline(loopMatch(loop, next))).toBe(expected);
  });

  it('spans the loop and the statement after it', () => {
    const loop = { ...guarded(returning('true')), start: 4 };
    const next = { ...returned('false'), end: 20 };
    const found = loopMatch(loop, next);

    expect([found?.start, found?.end]).toEqual([4, 20]);
  });

  it.each([
    ['a missing loop', undefined, returned('false')],
    ['a loop that is no foreach', make('while'), returned('false')],
    ['a missing next statement', guarded(returning('true')), undefined],
    ['a next statement that is no return', guarded(returning('true')), make('break')],
    ['a returned value that is no flag', guarded(returning('true')), make('return', [ITEMS])],
    ['a return without a value', guarded(returning('true')), make('return')],
    ['the same flag returned after the loop', guarded(returning('true')), returned('true')],
    [
      'a body with two statements',
      make('foreach', [NONE, X, ITEMS, make('block', [OK, OK])]),
      returned('false'),
    ],
    ['a body that is no if', loopOver(OK), returned('false')],
    ['an if with an else', guarded(returning('true'), returning('false')), returned('false')],
    [
      'a then with two statements',
      guarded(make('block', [OK, returned('true')])),
      returned('false'),
    ],
    ['a then that does not return', guarded(make('block', [make('break')])), returned('false')],
    [
      'a then that returns no flag',
      guarded(make('block', [make('return', [ITEMS])])),
      returned('false'),
    ],
    ['a then that returns nothing', guarded(make('block', [make('return')])), returned('false')],
  ])('keeps %s', (_, loop, next) => {
    expect(loopMatch(loop, next)).toBe(undefined);
  });

  it('joins the loop and the return that follows it inside a statement list', () => {
    const statements = rewriteStatements([guarded(returning('true')), returned('false')]);

    expect(statements.map(outline)).toEqual([`return(${FOUND})`]);
  });

  it('keeps a declaration without a value when the next statement is no assignment', () => {
    const declared = make('declare', [NONE, X, NONE]);

    expect(rewriteStatements([declared, returned('false')])).toEqual([declared, returned('false')]);
  });
});

describe('a negation of a negated any', () => {
  it('collapses to the any', () => {
    const any = make(EXPRESSION_KIND, [ITEMS], { value: 'any' });
    const twice = make('unary', [make('unary', [any], { value: '!' })], { value: '!' });

    expect([collapsedNegation(twice), collapsedNegation(any)]).toEqual([any, undefined]);
  });
});

describe('a library match inside an expression rewrite', () => {
  it('is returned in its canonical form', () => {
    const some = callOf(memberOf(ITEMS, 'some'), lambdaOver('x', OK));

    expect(outline(rewriteExpression(some, KEY_MODES.exact))).toBe(
      matchOutline('name:items', 'name:ok'),
    );
  });
});

describe('a logical test inside a library match', () => {
  const bodyOf = (found: TreeNode | undefined) =>
    found?.children[1]?.children[1]?.children[0]?.children[0];

  it.each([
    ['&&', true],
    ['||', true],
    ['+', undefined],
  ])('marks the operator %s as commutative: %s', (operator, commutes) => {
    const test = make('binary', [OK, ITEMS], { value: operator });
    const found = libraryMatch(callOf(memberOf(ITEMS, 'some'), lambdaOver('x', test)));

    expect(bodyOf(found)?.commutes).toBe(commutes);
  });
});

describe('canonical order of bitwise operands', () => {
  it('reads either order of the operands as the same value', () => {
    const body = (value: string) => `\n  const flags = ${value};`;

    expect(verdictOf(pair(body('limit | options'), body('options | limit')))).toBe('same');
  });
});

describe('a tree that keeps changing', () => {
  it('stops after the most rounds, each of which drops one negation of a branch', () => {
    const source = `function f(a) { if (${'!'.repeat(MAX_ROUNDS + 2)}a) { x(); } else { y(); } }`;
    const [unit] = javascriptUnits(source);

    expect(outline(canonicalTree(present(unit).tree).tree)).toBe(
      'function(none,parameters(parameter(none,name:a)),block(if(unary:!(unary:!(name:a)),' +
        'block(evaluate(call(name:x))),block(evaluate(call(name:y))))))',
    );
  });
});

describe('what a rewrite reads about its operands', () => {
  it('counts the target of a compound assignment as read and written', () => {
    const total = identifier('total', 'bound');
    const added = make('assign', [total, identifier('step', 'bound')], { value: '+=' });

    expect(accessesOf(added)).toEqual({
      reads: new Set(['total', 'step']),
      writes: new Set(['total']),
    });
  });

  it.each([
    [
      'a lambda body that does not just return',
      make('lambda', [
        make('parameters', []),
        make('block', [make('evaluate', [identifier('ok')])]),
      ]),
    ],
    ['an expression that is no method reference', make(EXPRESSION_KIND, [], { value: 'other' })],
  ])('reads no predicate from %s', (_case, predicate) => {
    const call = callOf(memberOf(identifier('items'), 'some'), predicate);

    expect(libraryMatch(call)).toBeUndefined();
  });
});
