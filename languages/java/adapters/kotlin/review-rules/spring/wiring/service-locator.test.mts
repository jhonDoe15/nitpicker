import { describe, expect, it } from 'vitest';
import { file, klass, parameter, property, type Loose } from '../../test-support/loose-facts.mts';
import { findingFactory } from '../../finding/review-finding.mts';
import { springFindings } from '../test-support/spring-test-facts.mts';

const IMPORTS = [
  'org.springframework.context.ApplicationContext',
  'org.springframework.context.ApplicationContextAware',
  'org.springframework.stereotype.Service',
].map((path) => ({ path, all: false }));

const SERVICE = { name: 'Service', type: 'Service', arguments: [] };

function locatorLines(overrides: Loose): number[] {
  const facts = file({
    imports: IMPORTS,
    locals: [],
    catches: [],
    literals: [],
    nullReturns: [],
    exceptionUses: [],
    throws: [],
    ...overrides,
  });
  return springFindings([facts], {
    finding: findingFactory(),
    manifest: { spring: true },
    projectFiles: [facts],
    projectRoot: '/missing',
    javaRoots: [],
  })
    .filter(({ rule }) => rule === 'SpringNoServiceLocator')
    .map(({ location }) => location.line);
}

const holder = klass('Holder', { line: 3, supers: ['ApplicationContextAware'] });
const companion = klass('Companion', { qualified: 'Holder.Companion', kind: 'companion', line: 5 });
const scopes = [
  { id: 0, k: 'class', name: 'Holder', qualified: 'Holder' },
  { id: 1, parent: 0, k: 'class', name: 'Companion', qualified: 'Holder.Companion' },
  { id: 2, parent: 1, k: 'fun', name: 'find', line: 7 },
];

describe('SpringNoServiceLocator in Kotlin', () => {
  it('passes a class that holds the context without looking a bean up', () => {
    const publisher = klass('Publisher', {
      line: 3,
      annotations: [SERVICE],
      primaryParameters: [parameter('context', 'ApplicationContext', { line: 3 })],
    });
    expect(locatorLines({ classes: [publisher], scopes: [], invocations: [] })).toEqual([]);
  });

  it('reports a holder and the static property its companion object keeps the context in', () => {
    const context = property('context', 'Holder.Companion', {
      line: 6,
      type: 'ApplicationContext',
    });
    expect(
      locatorLines({
        classes: [holder, companion],
        properties: [context],
        scopes,
        invocations: [],
      }),
    ).toEqual([3, 6]);
  });

  it('reports a class whose companion object looks a bean up', () => {
    const lookup = { line: 7, scope: 2, name: 'getBean', arguments: [], statement: false };
    expect(locatorLines({ classes: [holder, companion], scopes, invocations: [lookup] })).toEqual([
      3,
    ]);
  });

  it('reports only the interface of a configuration class that looks a bean up', () => {
    const lookup = { line: 7, scope: 2, name: 'getBean', arguments: [], statement: false };
    const configured = klass('Holder', {
      line: 3,
      supers: ['ApplicationContextAware'],
      annotations: [{ name: 'Configuration', type: 'Configuration', arguments: [] }],
    });
    const imports = [
      ...IMPORTS,
      { path: 'org.springframework.context.annotation.Configuration', all: false },
    ];

    expect(
      locatorLines({ imports, classes: [configured, companion], scopes, invocations: [lookup] }),
    ).toEqual([3]);
  });
});
