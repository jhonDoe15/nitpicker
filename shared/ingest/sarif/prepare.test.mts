import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { prepareSarif } from './prepare.mts';

const projectWith = useTempProjects('nitpicker-sarif-prepare-');

describe('prepareSarif', () => {
  it.each([
    { sourceRoot: '', file: 'demo/A.java' },
    { sourceRoot: '.', file: 'demo/A.java' },
    { sourceRoot: 'src/main/java', file: 'src/main/java/demo/A.java' },
  ])('places a finding of the source root "$sourceRoot" at $file', ({ sourceRoot, file }) => {
    const root = projectWith({ [file]: '' });
    const uri = `file://${path.join(root, sourceRoot, 'demo/A.java')}`;
    const prepared = prepareSarif(
      {
        runs: [{ results: [{ locations: [{ physicalLocation: { artifactLocation: { uri } } }] }] }],
      },
      {
        roots: [path.join(root, sourceRoot)],
        sourceRoots: [sourceRoot],
        projectRoot: root,
        identityKey: () => 'subject',
      },
    );
    expect(prepared).toEqual({
      runs: [
        {
          results: [
            {
              level: 'warning',
              locations: [{ physicalLocation: { artifactLocation: { uri: file } } }],
              partialFingerprints: { 'nitpicker/subject': 'subject' },
            },
          ],
        },
      ],
    });
  });
});
