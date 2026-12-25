import {
  FORWARDING_RULE,
  REVIEW_TOOL,
} from '../../../../../catalog/kotlin/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import type { ClassFact, FunctionFact } from '../../test-support/facts.mts';
import { routeOf, run, summary } from '../../test-support/facts.mts';
import type { Loose } from '../../test-support/loose-facts.mts';
import { argument, file, fn, importOf, klass, parameter } from '../../test-support/loose-facts.mts';
import { forward, params } from './test-support/forwarding-support.mts';
import { forwardingWrapperFindings } from './forwarding-wrappers.mts';

const target = (name = 'scaled', overrides: Loose = {}) =>
  fn(name, { parameters: params('cents'), returnType: 'Int', ...overrides });
const wrapper = (overrides: Loose = {}) =>
  fn('price', {
    line: 3,
    parameters: params('cents'),
    forward: forward('scaled', ['cents']),
    ...overrides,
  });

const MATH = { qualifier: 'Math' };
const COMPONENT = [importOf('org.springframework.stereotype.Component')];
const findingsFor = (functions: FunctionFact[], classes: ClassFact[] = []) =>
  run(forwardingWrapperFindings, [file({ functions, classes, imports: COMPONENT })]);

describe('forwarding wrapper in Kotlin', () => {
  it('reports a top-level function that only passes its parameter to a same-signature function', () => {
    const findings = findingsFor([wrapper(), target()]);

    expect(summary(findings)).toEqual([`${FORWARDING_RULE} price 3`]);
    expect(findings[0]?.tool).toBe(REVIEW_TOOL);
    expect(routeOf(findings[0]?.message ?? '')).toBe(
      'If this is intended, add {"rule":"pmd/StaticForwardingWrapper","paths":["src/main/kotlin/demo/Sample.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('reports an object member that forwards to an object member through its type name', () => {
    const util = klass('Util', { kind: 'object' });
    const twice = fn('twice', {
      owner: 'Util',
      parameters: params('a', 'b'),
      forward: forward('add', ['a', 'b'], { qualifier: 'Util' }),
    });
    const add = fn('add', { owner: 'Util', parameters: params('a', 'b') });

    expect(summary(findingsFor([twice, add], [util]))).toEqual([`${FORWARDING_RULE} Util.twice 1`]);
  });

  it.each([
    [
      'arguments in another order',
      { parameters: params('a', 'b'), forward: forward('scaled2', ['b', 'a']) },
    ],
    ['an extra argument', { forward: forward('scaled', ['cents', '1']) }],
    ['a changed argument', { forward: forward('scaled', ['cents * 2']) }],
    ['a call on an instance', { forward: forward('scaled', ['cents'], { qualifier: 'helper' }) }],
    ['a call to itself', { forward: forward('price', ['cents']) }],
    ['a factory named of', { name: 'of' }],
    ['a copy', { forward: forward('copyOf', ['cents']) }],
    ['a default parameter', { parameters: [parameter('cents', 'Int', { default: true })] }],
    ['a type parameter', { typeParameters: true }],
    ['an annotation', { annotations: ['JvmStatic'] }],
    ['an override', { modifiers: ['override'] }],
    ['an extension receiver', { receiver: 'String' }],
    [
      'a call with type arguments',
      { forward: forward('scaled', ['cents'], { typeArguments: true }) },
    ],
    [
      'a spread argument',
      {
        forward: {
          ...forward('scaled', ['cents']),
          arguments: [argument('cents', { spread: true })],
        },
      },
    ],
    ['no body call', { forward: undefined }],
  ])('allows %s', (_name, overrides) => {
    const functions = [
      wrapper(overrides),
      target(),
      target('scaled2', { parameters: params('a', 'b') }),
    ];

    expect(findingsFor(functions)).toEqual([]);
  });

  it('allows a function whose target has other parameter types or is not in the project', () => {
    const other = target('scaled', { parameters: [parameter('cents', 'Long')] });

    expect(findingsFor([wrapper(), other])).toEqual([]);
    expect(findingsFor([wrapper()])).toEqual([]);
  });

  it('allows a member of a class and of a Spring-annotated object', () => {
    const service = klass('Prices', {
      kind: 'object',
      annotations: [{ name: 'Component', text: '@Component' }],
    });
    const member = wrapper({ owner: 'Prices' });
    const sibling = target('scaled', { owner: 'Prices' });
    const plain = klass('Holder');
    const inClass = wrapper({ owner: 'Holder' });

    expect(findingsFor([member, sibling], [service])).toEqual([]);
    expect(findingsFor([inClass, target()], [plain])).toEqual([]);
  });

  it('ignores test sources', () => {
    const files = [
      file({ file: 'src/test/kotlin/demo/A.kt', test: true, functions: [wrapper(), target()] }),
    ];

    expect(run(forwardingWrapperFindings, files)).toEqual([]);
  });

  it('reports a function that passes its parameters to a library function through a type name', () => {
    const absOf = fn('absOf', {
      line: 4,
      parameters: params('x'),
      forward: forward('abs', ['x'], { qualifier: 'Math' }),
    });
    const constant = fn('read', {
      parameters: params('x'),
      forward: forward('abs', ['x'], { qualifier: 'INSTANCE' }),
    });

    expect(summary(findingsFor([absOf, constant]))).toEqual([`${FORWARDING_RULE} absOf 4`]);
  });

  it('reports a forward to a companion function through the type that owns the companion', () => {
    const owner = klass('Foo');
    const companion = klass('Companion', { qualified: 'Foo.Companion', kind: 'companion' });
    const make = fn('make', {
      owner: 'Foo.Companion',
      parameters: [parameter('name', 'String')],
      returnType: 'Foo',
    });
    const create = fn('create', {
      line: 9,
      parameters: [parameter('name', 'String')],
      returnType: 'Foo',
      forward: forward('make', ['name'], { qualifier: 'Foo' }),
    });

    expect(summary(findingsFor([create, make], [owner, companion]))).toEqual([
      `${FORWARDING_RULE} create 9`,
    ]);
  });

  it('skips a function whose enclosing class carries a Spring stereotype', () => {
    const service = klass('Service', { kind: 'object', annotations: [{ name: 'Component' }] });
    const inner = klass('Inner', { qualified: 'Service.Inner', kind: 'companion' });
    const twice = fn('twice', {
      owner: 'Service.Inner',
      parameters: params('a'),
      forward: forward('abs', ['a'], { qualifier: 'Math' }),
    });

    expect(findingsFor([twice], [service, inner])).toEqual([]);
  });

  it('resolves the stereotype through the Spring names, a fully qualified one included', () => {
    const twice = fn('twice', {
      owner: 'Setup',
      parameters: params('a'),
      forward: forward('abs', ['a'], { qualifier: 'Math' }),
    });
    const annotated = (name: string, type: string) =>
      findingsFor([twice], [klass('Setup', { kind: 'object', annotations: [{ name, type }] })]);

    expect(
      annotated('AutoConfiguration', 'org.springframework.boot.autoconfigure.AutoConfiguration'),
    ).toEqual([]);
    expect(summary(annotated('Suppress', 'Suppress'))).toEqual([
      `${FORWARDING_RULE} Setup.twice 1`,
    ]);
  });
});

describe('forwarding wrapper targets in Kotlin', () => {
  it('reports a forward to a library type written with its package', () => {
    const check = fn('checked', {
      line: 5,
      parameters: [parameter('value', 'String')],
      forward: forward('requireNonNull', ['value'], { qualifier: 'java.util.Objects' }),
    });

    expect(summary(findingsFor([check]))).toEqual([`${FORWARDING_RULE} checked 5`]);
  });

  it('allows a forward through a lowercase value', () => {
    const viaValue = fn('checked', {
      parameters: params('value'),
      forward: forward('scaled', ['value'], { qualifier: 'java.util.objects' }),
    });

    expect(findingsFor([viaValue, target()])).toEqual([]);
  });

  it('ignores a same-named object of another package that the wrapper does not import', () => {
    const own = klass('Math', { kind: 'object' });
    const abs = fn('abs', { owner: 'Math', parameters: [parameter('x', 'Long')] });
    const elsewhere = file({
      file: 'src/main/kotlin/demo/other/Math.kt',
      package: 'demo.other',
      classes: [own],
      functions: [abs],
    });
    const absOf = fn('absOf', {
      line: 4,
      parameters: params('x'),
      forward: forward('abs', ['x'], { qualifier: 'Math' }),
    });
    const wrapperFile = file({ functions: [absOf], imports: COMPONENT });
    const files = [wrapperFile, elsewhere];

    expect(summary(run(forwardingWrapperFindings, files))).toEqual([`${FORWARDING_RULE} absOf 4`]);
    wrapperFile.imports = [importOf('demo.other.Math')];

    expect(run(forwardingWrapperFindings, files)).toEqual([]);
  });

  it('matches an unqualified forward only to a function its file can see', () => {
    const elsewhere = file({
      file: 'src/main/kotlin/demo/other/Scale.kt',
      package: 'demo.other',
      functions: [target()],
    });
    const wrapperFile = file({ functions: [wrapper()] });
    const files = [wrapperFile, elsewhere];

    expect(run(forwardingWrapperFindings, files)).toEqual([]);
    wrapperFile.imports = [importOf('demo.other.scaled')];

    expect(summary(run(forwardingWrapperFindings, files))).toEqual([`${FORWARDING_RULE} price 3`]);
  });
});

describe('forwarding members of an anonymous object', () => {
  it('leaves them alone, having no type to call them through', () => {
    const member = wrapper({ owner: '<anonymous>', forward: forward('abs', ['cents'], MATH) });

    expect(findingsFor([member, target()])).toEqual([]);
    expect(summary(findingsFor([wrapper({ forward: forward('abs', ['cents'], MATH) })]))).toEqual([
      `${FORWARDING_RULE} price 3`,
    ]);
  });
});
