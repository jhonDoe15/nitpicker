import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { findEngine } from '../../engine/engine-binary.mts';
import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { engineTestFindings } from './engine-test-rules.mts';

const { createGitRepository } = useGitFixtures();

const SOURCE = 'class Price { int total() { return 1; } }\n';
const TEST = [
  'class PriceTest {',
  '  @Mock Price price;',
  '  @Test void total() { assertEquals(0, price.total()); }',
  '}',
].join('\n');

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
      ['test-asserts-a-mock', 'src/test/java/PriceTest.java'],
    ]);
  });

  it('does not start the engine without Java tests', () => {
    const given = project({ 'src/main/java/Price.java': SOURCE });
    expect(engineTestFindings('repository-hygiene', given, '/no/such/engine')).toEqual([]);
  });
});
