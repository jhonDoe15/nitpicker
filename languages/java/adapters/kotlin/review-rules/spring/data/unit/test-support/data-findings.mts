import { findingFactory } from '../../../../finding/review-finding.mts';
import { springFindings } from '../../../test-support/spring-test-facts.mts';
import type { Loose } from '../../../../test-support/loose-facts.mts';
import type { SpringRule } from '../../../typed/spring-shapes.mts';

export function annotation(type: string, args: Record<string, string> = {}): Loose {
  const name = type.slice(type.lastIndexOf('.') + 1);
  return {
    name,
    type: name,
    arguments: Object.entries(args).map(([key, text]) =>
      key === '' ? { text } : { name: key, text },
    ),
  };
}

export function imported(...paths: string[]): Loose[] {
  return paths.map((path) => ({ path, all: false }));
}

export function reportedBy(rules: SpringRule[], source: Loose): string[] {
  return springFindings([source], {
    finding: findingFactory(),
    manifest: { spring: true },
    projectFiles: [source],
    projectRoot: '/nonexistent',
    javaRoots: [],
    rules,
  }).map(({ identity, location }) => `${identity} @${String(location.line)}`);
}
