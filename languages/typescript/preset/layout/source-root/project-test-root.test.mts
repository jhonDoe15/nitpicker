import { describe, expect, it } from 'vitest';
import { isIntegrationTest } from '../../../adapters/slow-tests/integration-tests.mts';
import { resolveLayoutFor } from '../../layout.mts';
import { layoutKnipProductionConfig } from '../../unused-api/test-only/production-config.mts';

const layout = resolveLayoutFor({ layout: { sourceRoots: ['.'], testRoots: ['.'] } });

describe('a project that is a test root as a whole', () => {
  it('counts its integration folder as integration tests', () => {
    expect(
      ['integration/db.test.ts', 'unit/db.test.ts'].map((file) => isIntegrationTest(file, layout)),
    ).toEqual([true, false]);
  });

  it('has no production entries for knip', () => {
    const config = layoutKnipProductionConfig(
      { entry: ['index.ts', 'utils/render.ts'], project: [] },
      layout,
    );

    expect(config['entry']).toEqual(['server.js']);
  });
});
