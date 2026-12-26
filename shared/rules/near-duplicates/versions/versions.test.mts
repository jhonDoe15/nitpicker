import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings } from '../near-duplicates.mts';

function copy(name: string, limit = 10): string {
  return `function ${name}(store, query) {
  const rows = store.select('orders', query.filter, ${String(limit)});
  const shown = rows.filter((row) => row.visible && !row.archived);
  audit.record('orders', shown.length, query.user);
  return shown.map((row) => ({ id: row.id, total: row.total, owner: row.owner }));
}
`;
}

function other(name: string): string {
  return `function ${name}(order, prices) {
  const bill = prices.open(order.customer, order.terms);
  if (order.total > bill.limit) { bill.split(order.total / 2, prices.today()); }
  while (order.hasNext()) { bill.add(order.next(), prices.rate); }
  return bill.sign(order.owner);
}
`;
}

function unitsOf(files: Readonly<Record<string, string>>): FactUnit[] {
  return Object.entries(files).flatMap(([file, text]) =>
    javascriptUnits(text, { file }).map(({ name, start, end, tree }) => ({
      file,
      name,
      start,
      end,
      tokens: 10,
      final: false,
      tree,
    })),
  );
}

function findingsOf(
  files: Readonly<Record<string, string>>,
  isExcepted: (rule: string, ...files: string[]) => boolean = () => false,
) {
  return nearDuplicateFindings(unitsOf(files), { analyzerName: 'reuse', isExcepted });
}

function sentencesOf(files: Readonly<Record<string, string>>): string[] {
  return findingsOf(files).map(({ message }) => String(message.split(' If this is intended')[0]));
}

const NEWEST = 'data/data-40/src/Rows.js';
const TWINS = {
  'data/data-9/src/Rows.js': copy('load') + copy('find', 20),
  'data/data-31/src/Rows.js': copy('load') + copy('find', 20),
  [NEWEST]: copy('load') + copy('find', 20),
};
const COPY =
  'load is a copy of find (data/data-40/src/Rows.js:7) apart from 1 value (10 / 20). Extract one ' +
  'function that takes the differing values as parameters, and call it from both places.';

describe('modules kept once per version', () => {
  it('are one finding that names them, and copies inside are reported in the newest only', () => {
    expect(sentencesOf(TWINS)).toEqual([
      'data/data-40 is a copy of data/data-9 and data/data-31 in 2 functions, such as find and ' +
        'load. Move what they share into one module that all 3 use, and keep only the ' +
        'differences in each.',
      COPY,
    ]);
  });

  it('give the same findings in another order of the files', () => {
    const turned = Object.fromEntries(Object.entries(TWINS).toReversed());

    expect(sentencesOf(turned)).toEqual(sentencesOf(TWINS));
  });

  it('are told by one function', () => {
    const files = {
      'spark/v3.5/src/Rows.js': copy('load'),
      'spark/v4.1/src/Rows.js': copy('load', 20),
    };

    expect(sentencesOf(files)).toEqual([
      'spark/v4.1 is a copy of spark/v3.5 in 1 function, such as load. Move what they share into ' +
        'one module that both use, and keep only the differences in each.',
    ]);
  });

  it('keep their identity when a version is added', () => {
    const [before] = findingsOf(TWINS);
    const [after] = findingsOf({ ...TWINS, 'data/data-41/src/Rows.js': copy('load') });

    expect(before?.identity).toBe('near-duplicate:data/data-*#versions');
    expect(after?.identity).toBe(before?.identity);
  });

  it('give one finding for each family of modules', () => {
    const files = {
      'data/data-1/src/Rows.js': copy('load'),
      'data/data-2/src/Rows.js': copy('load'),
      'http/http-1/src/Bills.js': other('bill'),
      'http/http-2/src/Bills.js': other('bill'),
    };

    expect(findingsOf(files).map(({ path }) => path)).toEqual([
      'data/data-2/src/Rows.js',
      'http/http-2/src/Bills.js',
    ]);
  });

  it('say nothing where the rule has an exception', () => {
    expect(findingsOf(TWINS, (_, file) => file === NEWEST).map(({ path }) => path)).toEqual([
      'data/data-31/src/Rows.js',
      'data/data-31/src/Rows.js',
    ]);
    expect(findingsOf(TWINS, () => true)).toEqual([]);
  });
});

describe('a copy in an older version', () => {
  it('is reported when the newest version does not hold it', () => {
    const files = { ...TWINS, [NEWEST]: copy('load') };

    expect(sentencesOf(files)).toContain(COPY.replace('data-40', 'data-31'));
  });

  it('is reported when the function of the newest version is another one', () => {
    const files = { ...TWINS, [NEWEST]: copy('load') + other('find') };

    expect(sentencesOf(files)).toContain(COPY.replace('data-40', 'data-31'));
  });

  it('is reported when the functions of the newest version are copies with other code', () => {
    const files = {
      'data/data-31/src/Rows.js': copy('load') + copy('find', 20),
      [NEWEST]: other('load') + other('find').replace('/ 2', '/ 3'),
    };

    expect(sentencesOf(files)).toEqual([
      COPY.replace('data-40', 'data-31'),
      COPY.replace('10 / 20', '2 / 3'),
    ]);
  });

  it('is reported in the last version that holds it', () => {
    const files = { ...TWINS, [NEWEST]: other('load') + other('find').replace('/ 2', '/ 3') };
    const older = sentencesOf(files).filter((sentence) => sentence.includes('10 / 20'));

    expect(older).toEqual([COPY.replace('data-40', 'data-31')]);
  });

  it('is left to the newest version when a file outside has the same code', () => {
    const files = { ...TWINS, 'src/Shelf.js': copy('shelf', 30) };
    const [, found] = sentencesOf(files);

    expect(found).toBe(
      'shelf is a copy of find (data/data-40/src/Rows.js:7) and load ' +
        '(data/data-40/src/Rows.js:1) apart from 1 value (such as 10 / 20). Extract one function ' +
        'that takes the differing values as parameters, and call it from all 3 places.',
    );
  });
});
