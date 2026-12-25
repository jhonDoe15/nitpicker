import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { loopCases } from '../../../test-support/queries/loop-cases.mts';

const { tester, silent, reported } = loopCases('indexed-parts');

tester.run('no-io-in-loop leaves parts picked from their list alone', ioInLoop, {
  valid: [
    silent(
      'a part picked by the index of a loop over the parts',
      "const parts = chunk(ids, 500); for (let i = 0; i < parts.length; i += 1) { await db('users').whereIn('id', parts[i]).del(); }",
    ),
    silent(
      'a part picked by index and kept in a variable',
      "const chunks = chunk(ids, 500); for (let i = 0; i < chunks.length; i++) { const part = chunks[i]; await db('users').whereIn('id', part).del(); }",
    ),
    silent(
      'the parts with their index',
      "for (const [index, part] of chunk(ids, 500).entries()) { use(index); await db('users').whereIn('id', part).del(); }",
    ),
    silent(
      'parts shifted off until none is left',
      "const parts = chunk(ids, 500); while (parts.length > 0) { const part = parts.shift(); await db('users').whereIn('id', part).del(); }",
    ),
    silent(
      'a part popped straight into the query',
      "const batches = chunk(ids, 500); while (batches.length) { await db('users').whereIn('id', batches.pop()!).del(); }",
    ),
    silent(
      'a part picked by index with a count that rises by += 1',
      "const parts = chunk(ids, 500); for (let i = 0; i < parts.length; i += 1) { const part = parts[i]; await db('users').whereIn('id', part).del(); }",
    ),
    silent(
      'the callback of lodash.map over a chunk helper call',
      "declare const lodash: any; await Promise.all(lodash.map(chunk(rows, 100), (part: any) => db('users').insert(part)));",
    ),
    silent(
      'the callback of _.map over a chunk helper call',
      "await Promise.all(_.map(_.chunk(rows, 100), (part: any) => db('users').insert(part)));",
    ),
    silent(
      'the callback of _.forEach over the parts kept in a variable',
      "const parts = chunk(rows, 100); _.forEach(parts, async (part: any) => { await db('users').insert(part); });",
    ),
  ],
  invalid: [
    reported(
      'the entries read without their parts',
      "const parts = chunk(ids, 500); for (const [index] of parts.entries()) { await db('users').where({ id: index }).del(); }",
    ),
    reported(
      'the entries read as one pair',
      "const parts = chunk(ids, 500); for (const entry of parts.entries()) { await db('users').where({ id: entry[0] }).del(); }",
    ),
    reported(
      'the index counts down',
      "const parts = chunk(ids, 500); for (let i = 0; i < parts.length; i -= 1) { await db('users').where({ id: parts[i] }).del(); }",
    ),
    reported(
      'the index is raised in the body',
      "const parts = chunk(ids, 500); for (let i = 0; i < parts.length; ) { await db('users').where({ id: parts[i] }).del(); i += 2; }",
    ),
    reported(
      'the index does not start at the first part',
      "const parts = chunk(ids, 500); for (let i = 2; i < parts.length; i++) { await db('users').where({ id: parts[i] }).del(); }",
    ),
    reported(
      'the index is declared outside the loop',
      "const parts = chunk(ids, 500); let i = 0; for (; i < parts.length; i++) { await db('users').where({ id: parts[i] }).del(); }",
    ),
    reported(
      'a list shifted inside a loop over other values',
      "const batches = chunk(ids, 500); for (const id of ids) { use(id); await db('users').whereIn('id', batches.shift()).del(); }",
      'setQuery',
    ),
    reported(
      'the rows of a matrix picked by index are single rows',
      "declare const csv: string[][]; for (let i = 0; i < csv.length; i += 1) { await db('t').insert(csv[i]); }",
    ),
    reported(
      'the rows of a matrix shifted off are single rows',
      "declare const csv: string[][]; while (csv.length > 0) { const row = csv.shift(); await db('t').insert(row); }",
    ),
    reported(
      'the index runs one past the parts',
      "const parts = chunk(ids, 500); for (let i = 0; i <= parts.length; i += 1) { await db('users').whereIn('id', parts[i]).del(); }",
      'setQuery',
    ),
    reported(
      'the values of a map are single values',
      "const chunks = new Map<string, number>(); for (const [userId, count] of chunks.entries()) { use(userId); await db('users').where({ id: count }).del(); }",
    ),
    reported(
      'one item of the list picked by index',
      "for (let i = 0; i < ids.length; i += 1) { await db('users').where({ id: ids[i] }).del(); }",
    ),
    reported(
      'one item of the part picked by index',
      "const parts = chunk(ids, 500); for (let i = 0; i < parts.length; i += 1) { await db('users').where({ id: parts[i][0] }).del(); }",
    ),
    reported(
      'the index of the part, not the part',
      "for (const [index, part] of chunk(ids, 500).entries()) { use(part); await db('users').where({ id: index }).del(); }",
    ),
    reported(
      'the entries of a list that holds no parts',
      "for (const [index, id] of ids.entries()) { use(index); await db('users').where({ id }).del(); }",
    ),
    reported(
      'one item shifted off a list on every pass',
      "while (ids.length > 0) { const id = ids.shift(); await db('users').where({ id }).del(); }",
    ),
    reported(
      'the callback of _.map over the items of a list',
      "await Promise.all(_.map(ids, (id: string) => db('users').where({ id }).del()));",
      'concurrentQuery',
    ),
  ],
});
