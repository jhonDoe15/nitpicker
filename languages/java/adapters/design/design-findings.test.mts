import { describe, expect, it } from 'vitest';
import { designFindings } from './design-findings.mts';

describe('a design rule run that cannot read the sources', () => {
  it('reports what was thrown, also when it is not an Error', () => {
    const found = designFindings({
      projectRoot: '/nowhere',
      policy: {},
      listModules: () => {
        const thrown: unknown = 'no report';
        throw thrown;
      },
    });

    expect(found.map(({ message }) => message)).toEqual([
      'The design rules could not read the Java sources: no report',
    ]);
  });
});
