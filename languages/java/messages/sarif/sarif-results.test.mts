import { describe, expect, it } from 'vitest';
import { factsAt, factsReader } from '../sarif-results.mts';
import { temporaryProjectMaker } from '../../../../core/test-support/temporary-roots.mts';

const project = temporaryProjectMaker('nitpicker-sarif-results-');

function result(uri: unknown, region: Record<string, unknown>): unknown {
  return { locations: [{ physicalLocation: { artifactLocation: { uri }, region } }] };
}

describe('factsAt', () => {
  const reader = () => factsReader(project({ 'A.java': 'class A {}' }), (source) => source.length);

  it('gives the site without a column when the result has none', () => {
    expect(factsAt(result('A.java', { startLine: 1 }), reader())).toEqual({
      site: { file: 'A.java', position: { line: 1 } },
      facts: 10,
    });
  });

  it.each([
    ['names no file', result(undefined, { startLine: 1 })],
    ['names no line', result('A.java', {})],
    ['names a file that does not exist', result('B.java', { startLine: 1 })],
  ])('gives nothing for a result that %s', (_case, located) => {
    expect(factsAt(located, reader())).toBeUndefined();
  });
});
