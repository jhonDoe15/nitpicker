import { describe, expect, it } from 'vitest';
import { argumentTypes, declaredTypes, importsOf } from '../extract/creation/arg-types.mts';
import {
  catchProblem,
  catchText,
  isUnchecked,
  siteOf,
} from '../extract/creation/exceptions/catches.mts';
import { resultProblem, throwsProblem } from '../extract/creation/factory-problems.mts';
import { DECLARED, withUsage } from '../extract/creation/occurrences.mts';
import { boundsOf } from '../extract/creation/result/bounds.mts';
import { rewritten } from '../extract/creation/rewrite.mts';
import { present } from '../tree/nodes.mts';
import { nodeOf, nodesOf, javaTrees } from '../test-support/in-process/java-nodes.mts';
import type { FactoryGroup, NamedTypeHole } from '../extract-types.mts';

const { parseJava } = await javaTrees();

const TYPE_NAME = 'type_identifier';
const RESULT = [
  'a constructor of a differing type is used where its type matters:',
  'only a return, an assignment or a declared local may take it',
].join(' ');

function argumentsOf(body: string): string[] | undefined {
  const root = parseJava(
    `import java.util.Date; class C { void run(Date day, String s) { ${body} } }`,
  );
  const method = nodeOf(root, 'method_declaration');
  const env = { declared: declaredTypes(method), imports: importsOf(root) };
  return argumentTypes(present(nodesOf(root, 'object_creation_expression').at(-1)), env);
}

describe('the types of the arguments of a construction', () => {
  it.each([
    ['literals', 'new A(1, "x");', ['int', 'String']],
    ['declared names', 'long n = 0; new A(n, day, s);', ['long', 'Date', 'String']],
    ['calls with a known result', 'new A(day.getTime(), s.trim());', ['long', 'String']],
    ['one type declared twice', '{ int n; } int n; new A(n);', ['int']],
    ['two types of one name', '{ int n; } long n; new A(n);', undefined],
    ['an array', 'int n[]; new A(n);', undefined],
    ['an inferred local', 'var n = 1; new A(n);', undefined],
    ['a name declared nowhere', 'new A(other);', undefined],
    ['an expression', 'new A(1 + 2);', undefined],
    ['a call with arguments', 'new A(s.substring(1));', undefined],
    ['a call on nothing', 'new A(next());', undefined],
    ['a call on a call', 'new A(s.trim().length());', undefined],
    ['a call on an unknown name', 'new A(other.length());', undefined],
    ['a call on an unimported type', 'File f = null; new A(f.length());', undefined],
    ['a call on a primitive', 'int n = 0; new A(n.length());', undefined],
    ['a call with no known result', 'new A(s.hashCode());', undefined],
    ['a call named as an inherited member', 'new A(day.toString(), s.toString());', undefined],
    ['a call on a qualified type', 'java.sql.Time t = null; new A(t.getTime());', ['long']],
  ])('reads %s', (_name, body, expected) => {
    expect(argumentsOf(body)).toEqual(expected);
  });
});

function usageOf(first: string, second = first) {
  const root = parseJava(`class C { void a() { ${first} } void b() { ${second} } }`);
  const [a, b] = nodesOf(root, TYPE_NAME, 'T');
  const { kinds, usage } = withUsage({
    key: 'T',
    kind: 'type',
    occurrences: [{ a: present(a), b: present(b) }],
  });
  return [kinds, usage];
}

const CAUGHT = 'try { } catch (T e) { }';

describe('how the code uses a differing type', () => {
  it.each([
    ['a construction', 'new T();', [['creation'], 'type']],
    ['a construction with type arguments', 'new <Integer>T();', [[DECLARED], 'type']],
    ['an anonymous class', 'new T() {};', [[DECLARED], 'type']],
    ['a type argument of a construction', 'new A<T>();', [[DECLARED], 'type']],
    ['a declaration', 'T t;', [[DECLARED], 'type']],
    ['a catch clause', CAUGHT, [['catch'], 'exception']],
    ['a union catch clause', 'try { } catch (T | U e) { }', [[DECLARED], 'type']],
  ])('reads %s', (_name, body, expected) => {
    expect(usageOf(body)).toEqual(expected);
  });

  it('calls a type mixed when the copies use it differently', () => {
    expect(usageOf(CAUGHT, 'T t;')).toEqual([['mixed'], 'mixed']);
  });

  it('calls a type mixed when one is caught and another declared', () => {
    const root = parseJava(`class C { void a() { ${CAUGHT} T t; } }`);
    const found = nodesOf(root, TYPE_NAME, 'T');
    const occurrences = found.map((node) => ({ a: node, b: node }));

    expect(withUsage({ key: 'T', kind: 'type', occurrences }).usage).toBe('mixed');
  });
});

describe('where a construction of a differing type may stand', () => {
  it.each([
    ['a return', 'return new T();', undefined],
    ['a statement', 'new T();', undefined],
    ['an assigned value', 'x = new T();', undefined],
    ['a declared local', 'A x = new T();', undefined],
    ['an assignment target', 'new T().x = 1;', RESULT],
    ['an inferred local', 'var x = new T();', RESULT],
    ['an argument', 'use(new T());', RESULT],
    ['a receiver', 'A x = new T().get();', RESULT],
  ])('accepts or declines %s', (_name, body, expected) => {
    const root = parseJava(`class C { Object run() { ${body} } }`);

    expect(resultProblem(nodeOf(root, 'object_creation_expression'))).toBe(expected);
  });

  it('cannot tell what an unknown constructor throws', () => {
    const root = parseJava(
      'class C { void run() { try { new Thread(); } catch (Exception e) { } } }',
    );
    const type = nodeOf(root, TYPE_NAME, 'Thread');
    const pair = { a: type, b: type };
    const hole = { key: 'T', kind: 'type', name: 'T', usage: 'type', kinds: [] } as const;
    const caught = nodeOf(root, TYPE_NAME, 'Exception');
    const site = {
      ...siteOf(caught),
      hole: { ...hole, occurrences: [pair] },
      occurrence: { a: caught, b: caught },
    };

    expect(throwsProblem([{ hole: site.hole, types: [], occurrences: [pair] }], [site])).toBe(
      'the checked exceptions of a constructor of a differing type cannot be told from the source',
    );
  });
});

function caughtSite(statement: string) {
  const root = parseJava(`class C { void run() { ${statement} } }`);
  return { root, site: siteOf(nodeOf(root, TYPE_NAME, 'Bad')) };
}

describe('the catch clause of a differing exception', () => {
  it('needs a plain try statement', () => {
    const { site } = caughtSite('try (A a = open()) { } catch (Bad e) { }');

    expect(catchProblem(site, new Set())).toBe(
      'a catch clause of a differing exception type needs a try that is only a constructor call',
    );
  });

  it.each([
    ['an empty handler', 'catch (Bad e) {}', '  if (!failure', '(RuntimeException) ', 'Bad e'],
    ['a final parameter', 'catch (final Bad e) {}', '  if (!failure', '', 'final Bad e'],
  ])('rewrites %s', (_name, clause, start, cast, declared) => {
    const text = `try { } ${clause}`;
    const { site } = caughtSite(text);
    const source = present(site.tryNode.tree.rootNode.text);
    const names = { type: 'Bad', caught: 'caught', failure: 'failure', precise: cast === '' };

    expect(catchText(site, { names, unit: '  ', text: source }, (node) => node.text)).toBe(
      [
        'catch (Exception caught) {',
        `${start}.isInstance(caught)) {`,
        `    throw ${cast}caught;`,
        '  }',
        `  ${declared} = failure.cast(caught);}`,
      ].join('\n'),
    );
  });
});

describe('the kinds of exception a catch hole names', () => {
  it.each([
    ['an unchecked name', 'IllegalStateException', true],
    ['an unchecked name in full', 'java.io.UncheckedIOException', true],
    ['a checked name in full', 'java.io.IOException', false],
  ])('reads %s', (_name, type, unchecked) => {
    const root = parseJava(`class C { void run() { try { } catch (${type} e) { } } }`);
    const caught = present(nodeOf(root, 'catch_type').namedChild(0));

    expect(isUnchecked({ occurrences: [{ a: caught, b: caught }] })).toBe(unchecked);
  });
});

describe('rewriting a node', () => {
  it('keeps the text between the children and applies the rules it is given', () => {
    const root = parseJava('class C { int a = 1 + 2; }');
    const sum = nodeOf(root, 'binary_expression');
    const rules = new Map([[present(sum.namedChild(1)).id, () => '3']]);

    expect(rewritten(root, rules)).toBe('class C { int a = 1 + 3; }');
  });
});

const RETURNS_A = 'A a() { return new Made(); }';
const RETURNS_B = 'B b() { return new Made(); }';
const DECLINED = {
  declined:
    'a constructor of a differing type is returned or stored as a type the shared code cannot name',
};

function hole(name: string, occurrences: NamedTypeHole['occurrences']): NamedTypeHole {
  return { key: name, kind: 'type', name, usage: 'type', kinds: [], occurrences };
}

function madeTwice(first: string, second: string) {
  const root = parseJava(`class C { ${first} ${second} }`);
  const made = nodesOf(root, TYPE_NAME, 'Made');
  return { root, pair: { a: present(made[0]), b: present(made[1]) } };
}

function boundFor(first: string, second = first) {
  const { pair } = madeTwice(first, second);
  const group: FactoryGroup = { hole: hole('T', [pair]), types: [], occurrences: [pair] };
  const result = boundsOf([group], [group.hole]);
  return result.declined === undefined ? Object.fromEntries(result.bounds) : result;
}

const NONE = {};

describe('the bound a constructed type needs', () => {
  it.each([
    ['a discarded value', 'void a() { new Made(); }', NONE],
    ['a returned Object', 'Object a() { return new Made(); }', NONE],
    ['a returned interface', 'Closeable a() { return new Made(); }', { T: 'Closeable' }],
    ['a declared local', 'void a() { Shape s = new Made(); }', { T: 'Shape' }],
    ['an assigned local', 'void a() { Shape s; s = new Made(); }', { T: 'Shape' }],
    ['an assigned parameter', 'void a(Shape s) { s = new Made(); }', { T: 'Shape' }],
    ['a generic return', 'List<String> a() { return new Made(); }', DECLINED],
    ['an array declarator', 'void a() { Shape s[] = new Made(); }', DECLINED],
    ['an assigned array', 'void a() { Shape s[]; s = new Made(); }', DECLINED],
    ['an assigned field', 'void a() { this.s = new Made(); }', DECLINED],
    ['an assigned name declared elsewhere', 'void a() { s = new Made(); }', DECLINED],
    ['a name declared twice', 'void a() { { Shape s; } Shape s; s = new Made(); }', DECLINED],
    ['an argument', 'void a() { use(new Made()); }', DECLINED],
    ['a return in a lambda', 'Object a() { return () -> { return new Made(); }; }', DECLINED],
    ['a field initialiser', 'Object s = new Made();', DECLINED],
  ])('reads %s', (_name, method, expected) => {
    expect(boundFor(method)).toEqual(expected);
  });

  it.each([
    [
      'one discards what the other returns',
      'void a() { new Made(); }',
      'A b() { return new Made(); }',
    ],
    ['they return different types', RETURNS_A, RETURNS_B],
    ['only one has a target', RETURNS_A, 'void b() { use(new Made()); }'],
  ])('declines when %s', (_name, first, second) => {
    expect(boundFor(first, second)).toEqual(DECLINED);
  });

  function typedBy(returned: (root: ReturnType<typeof parseJava>) => NamedTypeHole) {
    const { root, pair } = madeTwice(RETURNS_A, RETURNS_B);
    const made = hole('T', [pair]);
    return boundsOf([{ hole: made, types: [], occurrences: [pair] }], [returned(root), made]);
  }

  function returnTypes(root: ReturnType<typeof parseJava>) {
    const names = ['A', 'B'].map((name) => present(nodesOf(root, TYPE_NAME, name)[0]));
    return { a: present(names[0]), b: present(names[1]) };
  }

  it('declines a return type that is another differing type', () => {
    expect(typedBy((root) => hole('R', [returnTypes(root)]))).toEqual(DECLINED);
  });

  it('needs no bound when the return type is the constructed type itself', () => {
    const { root, pair } = madeTwice(RETURNS_A, RETURNS_B);
    const own = hole('T', [returnTypes(root), pair]);

    expect(boundsOf([{ hole: own, types: [], occurrences: [pair] }], [own])).toEqual({
      bounds: new Map(),
    });
  });

  it('declines when one type needs two bounds', () => {
    const one = madeTwice(RETURNS_A, 'A b() { return new Made(); }').pair;
    const two = madeTwice('B a() { return new Made(); }', RETURNS_B).pair;
    const made = hole('T', [one]);
    const groups = [one, two].map((pair) => ({ hole: made, types: [], occurrences: [pair] }));

    expect(boundsOf(groups, [made])).toEqual(DECLINED);
    expect(boundsOf([{ hole: made, types: [], occurrences: [one, two] }], [made])).toEqual(
      DECLINED,
    );
  });
});
