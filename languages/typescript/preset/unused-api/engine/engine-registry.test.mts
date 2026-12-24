import { describe, expect, it } from 'vitest';
import { resolveLayoutFor } from '../../layout.mts';
import { loadPackages } from '../workspace/packages.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { engineRegistryPart } from './engine-registry.mts';

const { projectWith } = useTemporaryProjects('nitpicker-engine-registry-');

describe('the engine part of the unused API check', () => {
  it('is left to the compiler when the config sits outside the project root', () => {
    const projectRoot = projectWith({ 'package.json': '{}' });
    const layout = resolveLayoutFor({ layout: {} });

    expect(
      engineRegistryPart({
        projectRoot,
        configPath: '/elsewhere/tsconfig.json',
        packagesInfo: loadPackages(projectRoot, layout),
        layout,
        react: false,
        environment: {},
      }),
    ).toBeUndefined();
  });
});
