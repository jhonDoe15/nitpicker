import { expect, it, describe } from 'vitest';
import { queryProblemMessage } from './query-text.mts';

describe('queryProblemMessage', () => {
  it('formats a message that shows the text', () => {
    expect(queryProblemMessage({ kind: 'count', columns: 3, values: 2 })).toBe(
      'The INSERT lists 3 columns but 2 values. Give each column one value or bind placeholder.',
    );
    expect(queryProblemMessage({ kind: 'operand', snippet: 'a =' })).toBe(
      'The query text `...a =...` has a comparison operator with no operand after it, ' +
        'so the statement fails on the path that uses this fragment. Add a bind placeholder or the value.',
    );
    expect(queryProblemMessage({ kind: 'joined', snippet: 'tWHERE' })).toBe(
      'The query parts join into `...tWHERE...`, which runs two words together. ' +
        'Start each appended fragment with a space.',
    );
  });
});
