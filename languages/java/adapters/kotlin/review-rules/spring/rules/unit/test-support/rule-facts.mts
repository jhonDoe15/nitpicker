import { findingFactory } from '../../../../finding/review-finding.mts';
import { scope, sourceFile, springFindings } from '../../../test-support/spring-test-facts.mts';
import type { Loose } from '../../../../test-support/loose-facts.mts';

export function annotation(type: string, ...texts: string[]): Loose {
  return { name: type, type, arguments: texts.map((text) => ({ text })) };
}

export function invocation(name: string, overrides: Loose = {}): Loose {
  return { name, line: 1, scope: 1, arguments: [], ...overrides };
}

export function memberScopes(owner: string, ...functions: string[]): Loose[] {
  return [
    scope(0, 'class', { name: owner, qualified: owner }),
    ...functions.map((name, index) => scope(index + 1, 'fun', { name, line: 1, parent: 0 })),
  ];
}

export function reported(
  overrides: Loose,
  { rules, manifest = {} }: { rules: string[]; manifest?: Loose },
): string[] {
  const facts = sourceFile({ locals: undefined, ...overrides });
  return springFindings([facts], {
    finding: findingFactory(),
    manifest: { spring: true, ...manifest },
    projectFiles: [facts],
    projectRoot: '/nonexistent',
    javaRoots: [],
  })
    .filter(({ rule }) => rules.includes(rule))
    .map(({ location, symbol }) => `${String(location.line)} ${symbol}`);
}
