import { describe, expect, it } from 'vitest';
import {
  file,
  findingFactory,
  fn,
  klass,
  parameter,
  springFindings,
  type Loose,
} from '../../spring-test-facts.mts';

const IMPORTS = [
  'org.springframework.transaction.annotation.Transactional',
  'org.springframework.context.annotation.Configuration',
  'org.springframework.context.annotation.Bean',
  'org.springframework.beans.factory.annotation.Value',
  'org.springframework.stereotype.Service',
].map((path) => ({ path, all: false }));

function annotation(name: string, ...texts: string[]): Loose {
  return { name, type: name, arguments: texts.map((text) => ({ text })) };
}

function linesOf(rule: string, overrides: Loose): number[] {
  const facts = file({
    imports: IMPORTS,
    scopes: [{ id: 0, k: 'class', name: 'Ledger', qualified: 'Ledger' }],
    catches: [],
    literals: [],
    nullReturns: [],
    exceptionUses: [],
    throws: [],
    locals: [],
    invocations: [],
    ...overrides,
  });
  return springFindings([facts], {
    finding: findingFactory(),
    manifest: { spring: true },
    projectFiles: [facts],
    projectRoot: '/missing',
    javaRoots: [],
  })
    .filter((found) => found.rule === rule)
    .map(({ location }) => location.line);
}

describe('SpringValueSecretDefault in Kotlin', () => {
  function reported(type: string, fallback: string): number[] {
    return linesOf('SpringValueSecretDefault', {
      classes: [klass('Ledger')],
      functions: [
        fn('configure', {
          owner: 'Ledger',
          parameters: [
            parameter('flag', type, {
              line: 7,
              annotationEntries: [
                annotation('Value', `"\\\${client.use-credentials:${fallback}}"`),
              ],
            }),
          ],
        }),
      ],
    });
  }

  it.each([
    ['Boolean', 'false'],
    ['Int?', '10'],
    ['String', 'TRUE'],
  ])('skips a %s parameter that defaults to %s', (type, fallback) => {
    expect(reported(type, fallback)).toEqual([]);
  });

  it('reports a text secret with a default', () => {
    expect(reported('String', 'changeme')).toEqual([7]);
  });
});

describe('SpringLiteConfiguration in Kotlin', () => {
  function reported(entry?: string): number[] {
    return linesOf('SpringLiteConfiguration', {
      classes: [klass('Ledger', { line: 3, annotations: [annotation('Configuration')] })],
      functions:
        entry === undefined
          ? []
          : [fn('build', { owner: 'Ledger', annotationEntries: [annotation(entry)] })],
    });
  }

  it('skips a configuration that declares no bean method', () => {
    expect(reported()).toEqual([]);
  });

  it('reports a configuration with a bean method', () => {
    expect(reported('Bean')).toEqual([3]);
  });
});

describe('SpringProxySelfCall in Kotlin with overloads of one arity', () => {
  function reported(argument: string, plain: string, annotated: string): number[] {
    return linesOf('SpringProxySelfCall', {
      classes: [klass('Ledger', { annotations: [annotation('Service')] })],
      functions: [
        fn('caller', { owner: 'Ledger', line: 10 }),
        fn('index', {
          owner: 'Ledger',
          line: 20,
          parameters: [parameter('id', annotated)],
          annotationEntries: [annotation('Transactional')],
        }),
        fn('index', { owner: 'Ledger', line: 30, parameters: [parameter('all', plain)] }),
      ],
      scopes: [
        { id: 0, k: 'class', name: 'Ledger', qualified: 'Ledger' },
        { id: 1, parent: 0, k: 'fun', name: 'caller', line: 10 },
      ],
      invocations: [
        { line: 11, scope: 1, name: 'index', arguments: [{ text: argument }], statement: true },
      ],
    });
  }

  it.each([
    ['true', 'Boolean', 'String'],
    ['"a"', 'String', 'Long'],
    ['1', 'Int', 'Any'],
  ])('skips %s, which runs the unannotated %s overload', (argument, plain, annotated) => {
    expect(reported(argument, plain, annotated)).toEqual([]);
  });

  it.each([
    ['"a"', 'Boolean', 'String'],
    ['1', 'String', 'Long'],
    ['id', 'Boolean', 'String'],
  ])('reports %s when the annotated overload can take it', (argument, plain, annotated) => {
    expect(reported(argument, plain, annotated)).toEqual([11]);
  });
});
