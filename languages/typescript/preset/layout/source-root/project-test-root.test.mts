import { describe, expect, it } from 'vitest';
import { isIntegrationTest } from '../../../adapters/slow-tests/integration-tests.mts';
import { resolveLayoutFor } from '../../layout.mts';
import { layoutKnipProductionConfig } from '../../unused-api/test-only/production-config.mts';
import { isInRootFolder } from './root-paths.mts';

const layout = resolveLayoutFor({ layout: { sourceRoots: ['.'], testRoots: ['.'] } });
const CWD = '/repo/test';

describe('a project that is a test root as a whole', () => {
  it('finds a folder of the root from the project folder only', () => {
    const inFolder = (file: string, roots: string[]) =>
      isInRootFolder(file, { roots, folder: 'integration', cwd: CWD });

    expect([
      inFolder(`${CWD}/integration/a.ts`, ['.']),
      inFolder('integration/a.ts', ['.']),
      inFolder(`${CWD}/unit/integration/a.ts`, ['.']),
      inFolder('/repo/integration/a.ts', ['.']),
      inFolder('/repo/test/integration/a.ts', ['test']),
      inFolder(`${CWD}/unit/a.ts`, ['test']),
    ]).toEqual([true, true, false, false, true, false]);
  });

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
