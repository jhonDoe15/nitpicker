import { describe, expect, it } from 'vitest';
import { buildFiles } from './build-files.mts';

describe('buildFiles', () => {
  it('leaves out a listed build file that cannot be read', () => {
    const source = {
      paths: () => ['pom.xml', 'module/build.gradle'],
      readMany: () => new Map([['pom.xml', '<project/>']]),
    };

    expect(buildFiles(source)).toEqual({
      files: [{ file: 'pom.xml', kind: 'xml', text: '<project/>' }],
      skipped: 0,
    });
  });
});
