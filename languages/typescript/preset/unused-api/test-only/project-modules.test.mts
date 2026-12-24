import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { resolveLayoutFor } from '../../layout.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { loadPackages } from '../workspace/packages.mts';
import { exportLineOf, projectModules } from './project-modules.mts';

const { projectWith } = useTemporaryProjects('nitpicker-project-modules-', {
  resolveSymlinks: true,
});

describe('the modules of a project', () => {
  it('links nothing for an import that does not resolve or a file that is not code', () => {
    const root = projectWith({
      'package.json': '{"name":"app"}',
      'src/a.ts': "import data from './data.json';\nimport x from './missing';\nx(data);\n",
      'src/data.json': '{}',
    });
    const layout = resolveLayoutFor({ layout: {} });
    const moduleOf = projectModules({ packagesInfo: loadPackages(root, layout), layout });
    const { references } = moduleOf(path.join(root, 'src/a.ts'));

    expect(references.map(({ source }) => path.relative(root, source))).toEqual(['src/data.json']);
    expect(moduleOf(path.join(root, 'src/data.json'))).toEqual({ edges: [], references: [] });
  });

  it('gives no line for an export of a file that is not code', () => {
    expect(exportLineOf('missing.json', 'a')).toBeUndefined();
  });
});
