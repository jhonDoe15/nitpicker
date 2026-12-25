import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { loopCases } from '../../../test-support/queries/loop-cases.mts';

const { tester, silent, reported } = loopCases('made-lists');

const CHUNKS = 'for (const part of chunk(ids, 500)) {';

tester.run('no-io-in-loop leaves a list made from a part alone', ioInLoop, {
  valid: [
    silent(
      'an inner loop fills the list from the part',
      `${CHUNKS} const values: object[] = []; for (const id of part) { values.push({ id }); } await db('users').insert(values); }`,
    ),
    silent(
      'an inner loop over a variable declared before it fills the list',
      `${CHUNKS} const values: object[] = []; let id: string; for (id of part) { values.push({ id }); } await db('users').insert(values); }`,
    ),
    silent(
      'forEach over the part fills the list',
      `${CHUNKS} const values: object[] = []; part.forEach((id: string) => { values.push({ id }); }); await db('users').insert(values); }`,
    ),
    silent(
      'the next query takes all rows that a query of the part returned',
      `${CHUNKS} const found = await db('users').whereIn('id', part).select('id'); await db('orders').whereIn('userId', found.map((row) => row.id)).del(); }`,
    ),
    silent(
      'the rows of the second query go into a third one',
      `${CHUNKS} const found = await db('users').whereIn('id', part); const orders = await db('orders').whereIn('userId', found); await db('items').whereIn('orderId', orders).del(); }`,
    ),
  ],
  invalid: [
    reported(
      'the part is walked by a function passed by name',
      `${CHUNKS} const values: object[] = []; part.forEach(use); await db('users').where({ id: values[0] }).del(); }`,
    ),
    reported(
      'the callback over the part takes no item',
      `${CHUNKS} const values: object[] = []; part.forEach(() => { values.push({ id: ids[0] }); }); await db('users').where({ id: values[0] }).del(); }`,
    ),
    reported(
      'the inner loop fills the list of an object',
      `${CHUNKS} const holder: { values: object[] } = { values: [] }; for (const id of part) { holder.values.push({ id }); } await db('users').where({ id: ids[0] }).del(); }`,
    ),
    {
      ...reported(
        'a query per item that takes a list made by a helper named like a batch',
        "declare function toBatch(a: string): string[]; for (const org of ids) { const members = await db('m').whereIn('role', toBatch(org)); await db('x').whereIn('id', members).del(); }",
      ),
      errors: [{ messageId: 'setQuery' }],
    },
    reported(
      'the list is filled from something else than the part',
      `${CHUNKS} use(part); const values: object[] = []; for (const id of ids) { values.push({ id }); } await db('users').insert(values); }`,
    ),
    reported(
      'the inner loop pushes a value that does not come from the part',
      `${CHUNKS} const values: object[] = []; for (const id of part) { use(id); values.push({ id: ids[0] }); } await db('users').insert(values); }`,
    ),
    reported(
      'one row that a query of the part returned',
      `${CHUNKS} const found = await db('users').whereIn('id', part); await db('orders').where({ userId: found[0] }).del(); }`,
    ),
    {
      ...reported(
        'the rows of a query that takes no part',
        `${CHUNKS} use(part); const found = await db('users').where({ id: ids[0] }); await db('orders').whereIn('userId', found).del(); }`,
      ),
      errors: [{ messageId: 'query' }, { messageId: 'setQuery' }],
    },
  ],
});
