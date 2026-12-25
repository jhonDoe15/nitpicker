import { describe, expect, it } from 'vitest';
import { javascriptUnits } from './test-support/javascript.mts';
import { present } from './tree/nodes.mts';
import { wholeMatchCheck } from './whole-match.mts';

const SHARED_RUN = `const rows = store.select(query.table, query.filter);
    const shown = rows.filter((row) => row.visible && !row.archived);
    audit.record(query.table, shown.length, query.user, query.reason);
    metrics.count('rows', shown.length, { table: query.table, user: query.user });`;

function unitOf(name: string, end: string) {
  const text = `function ${name}(store, query) { ${SHARED_RUN} ${end} }`;
  return present(javascriptUnits(text, { file: `${name}.js` })[0]);
}

describe('the check whether one function is a whole copy of another', () => {
  const first = unitOf('first', 'return shown.map((row) => row.id);');

  it.each([
    ['the same', 'return shown.map((row) => row.id);', 'same'],
    ['one value apart', 'return shown.map((row) => row.name);', 'parameterizable'],
  ])('holds for a copy that is %s', (_name, end, verdict) => {
    expect(wholeMatchCheck()(first, unitOf('other', end))?.verdict).toBe(verdict);
  });

  it('does not hold for a function that only shares a run of statements', () => {
    const left = unitOf('left', 'if (shown.length > 9) { throw new Error(query.table); }');
    const right = unitOf('right', 'mail.send(shown); mail.flush();');

    expect(wholeMatchCheck()(left, right)).toBeUndefined();
  });
});
