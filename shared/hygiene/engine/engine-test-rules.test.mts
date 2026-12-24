import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { findEngine } from '../../engine/engine-binary.mts';
import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { engineTestFindings } from './engine-test-rules.mts';

const { createGitRepository } = useGitFixtures();

const SOURCE = 'class Price { static int total(int a, int b) { return a + a * b; } }\n';
const TEST =
  'class PriceTest { @Test void total() { assertEquals(2 + 2 * 3, Price.total(2, 3)); } }\n';

function project(files: Record<string, string>) {
  return { projectRoot: createGitRepository(files).root, files: Object.keys(files) };
}

describe('engine test rules', () => {
  it.skipIf(findEngine(engineEnvironment()) === undefined)('reports what the engine finds', () => {
    const given = project({
      'src/main/java/Price.java': SOURCE,
      'src/test/java/PriceTest.java': TEST,
    });
    const findings = engineTestFindings('repository-hygiene', given);
    expect(findings.map(({ rule, path }) => [rule, path])).toEqual([
      ['test-mirrors-implementation', 'src/test/java/PriceTest.java'],
    ]);
  });

  it.skipIf(findEngine(engineEnvironment()) === undefined)('numbers repeated findings', () => {
    const line = 'assertEquals(2 + 2 * 3, Price.total(2, 3));';
    const given = project({
      'src/main/java/Price.java': SOURCE,
      'src/test/java/PriceTest.java': `class PriceTest { @Test void total() {\n${line}\n${line}\n} }\n`,
    });
    const identities = engineTestFindings('repository-hygiene', given).map((one) => one.identity);
    expect(new Set(identities).size).toBe(2);
  });

  it('does not start the engine without Java tests', () => {
    const given = project({ 'src/main/java/Price.java': SOURCE });
    expect(engineTestFindings('repository-hygiene', given, '/no/such/engine')).toEqual([]);
  });
});
