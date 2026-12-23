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
