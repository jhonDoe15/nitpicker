import { describe, expect, it } from 'vitest';
import { file, fn, klass, parameter, type Loose } from '../../../test-support/loose-facts.mts';
import { findingFactory } from '../../../finding/review-finding.mts';
import { springFindings } from '../../test-support/spring-test-facts.mts';

const IMPORTS = [
  'org.springframework.transaction.annotation.Transactional',
  'org.springframework.context.annotation.Configuration',
  'org.springframework.context.annotation.Bean',
  'org.springframework.beans.factory.annotation.Value',
  'org.springframework.stereotype.Service',
].map((path) => ({ path, all: false }));

const SCHEDULING = [
  'org.springframework.scheduling.annotation.Scheduled',
  'org.springframework.scheduling.annotation.Async',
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
    ['"a"', 'Boolean', 'CharSequence'],
  ])('reports %s when the annotated overload can take it', (argument, plain, annotated) => {
    expect(reported(argument, plain, annotated)).toEqual([11]);
  });
});

describe('SpringProxySelfCall in Kotlin with named arguments', () => {
  it('keeps every overload that takes the call, whatever order the names come in', () => {
    const lines = linesOf('SpringProxySelfCall', {
      classes: [klass('Ledger', { annotations: [annotation('Service')] })],
      functions: [
        fn('caller', { owner: 'Ledger', line: 10 }),
        fn('index', {
          owner: 'Ledger',
          line: 20,
          parameters: [parameter('id', 'String'), parameter('force', 'Boolean')],
          annotationEntries: [annotation('Transactional')],
        }),
        fn('index', {
          owner: 'Ledger',
          line: 30,
          parameters: [parameter('x', 'Int'), parameter('y', 'Int')],
        }),
      ],
      scopes: [
        { id: 0, k: 'class', name: 'Ledger', qualified: 'Ledger' },
        { id: 1, parent: 0, k: 'fun', name: 'caller', line: 10 },
      ],
      invocations: [
        {
          line: 11,
          scope: 1,
          name: 'index',
          arguments: [
            { name: 'force', text: 'true' },
            { name: 'id', text: '"a"' },
          ],
          statement: true,
        },
      ],
    });

    expect(lines).toEqual([11]);
  });
});

describe('SpringScheduledFixedDelay in Kotlin', () => {
  function reported(entries: string[], classEntries: string[] = []): number[] {
    return linesOf('SpringScheduledFixedDelay', {
      imports: [...IMPORTS, ...SCHEDULING],
      classes: [klass('Ledger', { annotations: classEntries.map((name) => annotation(name)) })],
      functions: [
        fn('tick', {
          owner: 'Ledger',
          line: 5,
          annotationEntries: [
            { name: 'Scheduled', type: 'Scheduled', arguments: [{ name: 'fixedRate', text: '1' }] },
            ...entries.map((name) => annotation(name)),
          ],
        }),
      ],
    });
  }

  it('skips a fixed rate task of a pooled scheduler', () => {
    expect(reported([])).toEqual([]);
  });

  it('reports one that is async itself or through its class', () => {
    expect(reported(['Async'])).toEqual([5]);
    expect(reported([], ['Async'])).toEqual([5]);
  });
});

describe('SpringCsrfDisabled in Kotlin', () => {
  function reported(manager: string): number[] {
    const call = (name: string, line: number, after: string[] = []) => ({
      line,
      scope: 1,
      name,
      arguments: [],
      after,
      statement: true,
    });
    return linesOf('SpringCsrfDisabled', {
      functions: [fn('chain', { owner: 'Ledger', line: 3 })],
      scopes: [
        { id: 0, k: 'class', name: 'Ledger', qualified: 'Ledger' },
        { id: 1, parent: 0, k: 'fun', name: 'chain', line: 3 },
      ],
      invocations: [
        call('csrf', 4, ['disable']),
        call('oauth2ResourceServer', 5),
        call(manager, 6),
      ],
    });
  }

  it('takes an authentication manager resolver as bearer token authentication', () => {
    expect(reported('authenticationManagerResolver')).toEqual([]);
    expect(reported('bearerTokenResolver')).toEqual([4]);
  });
});

describe('SpringValueSecretDefault from a default value annotation', () => {
  it('reports a secret parameter with a literal default', () => {
    const found = linesOf('SpringValueSecretDefault', {
      classes: [klass('Ledger')],
      functions: [
        fn('configure', {
          owner: 'Ledger',
          parameters: [
            parameter('password', 'String', {
              line: 9,
              annotationEntries: [
                annotation(
                  'org.springframework.boot.context.properties.bind.DefaultValue',
                  '"changeme"',
                ),
              ],
            }),
          ],
        }),
      ],
    });

    expect(found).toEqual([9]);
  });
});

describe('SpringNullOnlyConfigCheck in Kotlin', () => {
  it.each([
    { subject: 'name', expected: [4] },
    { subject: 'this.name', expected: [] },
    { subject: 'getProperty("name")', expected: [] },
  ])('reads a null test of $subject', ({ subject, expected }) => {
    const found = linesOf('SpringNullOnlyConfigCheck', {
      classes: [klass('Ledger')],
      functions: [
        fn('configure', {
          owner: 'Ledger',
          parameters: [parameter('name', 'String?', { annotationEntries: [annotation('Value')] })],
        }),
      ],
      scopes: [
        { id: 0, k: 'class', name: 'Ledger', qualified: 'Ledger' },
        { id: 1, k: 'fun', name: 'configure', line: 1, parent: 0 },
      ],
      nullTests: [{ operator: '==', subject, line: 4, scope: 1 }],
    });

    expect(found).toEqual(expected);
  });
});
