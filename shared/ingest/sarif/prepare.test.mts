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
    const result = {
      level: 'warning',
      locations: [{ physicalLocation: { artifactLocation: { uri: file } } }],
      partialFingerprints: { 'nitpicker/subject': 'subject' },
    };
    expect(prepared).toEqual({ runs: [{ results: [result] }] });
  });

  it.each([
    { uri: 'demo/A.java', file: 'src/tools/A.java' },
    { uri: 'demo/Gone.java', file: 'demo/Gone.java' },
    { uri: 'tools/B.java', file: 'tools/B.java' },
  ])('asks where $uri lies when no source root has it', ({ uri, file }) => {
    const root = projectWith({ 'src/tools/A.java': '', 'tools/B.java': '' });
    const locations = [{ physicalLocation: { artifactLocation: { uri } } }];
    const prepared = prepareSarif(
      { runs: [{ results: [{ locations }] }] },
      {
        roots: [root],
        sourceRoots: ['src'],
        projectRoot: root,
        locate: (directory, name) =>
          `${directory}/${name}` === 'demo/A.java' ? 'src/tools/A.java' : undefined,
        identityKey: () => undefined,
      },
    );

    expect(prepared).toEqual({
      runs: [
        {
          results: [
            {
              level: 'warning',
              locations: [{ physicalLocation: { artifactLocation: { uri: file } } }],
            },
          ],
        },
      ],
    });
  });
});
