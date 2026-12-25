import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { loopCases } from '../../../test-support/queries/loop-cases.mts';

const { tester, silent, reported } = loopCases('counted-pages');

const COUNTED =
  'const pages = Math.ceil(total / 500); for (let page = 0; page < pages; page += 1) {';
const SHIFTED =
  'let offset = 0; while (true) { const { list } = await fetchRemote(db, { offset, limit: 100 });';
const UNTIL_EMPTY = 'if (list.length === 0) break;';

tester.run('no-io-in-loop leaves pages whose count is known first alone', ioInLoop, {
  valid: [
    silent(
      'the page number is compared with the page count',
      `${COUNTED} await prisma.user.findMany({ skip: page * 500, take: 500 }); }`,
    ),
    silent(
      'the pages of a counted loop are used',
      `${COUNTED} const found = await prisma.user.findMany({ skip: page * 500, take: 500 }); use(found); }`,
    ),
    silent(
      'the count is written first',
      'for (let page = 0; total > page; page += 1) { await prisma.user.findMany({ skip: page * 500, take: 500 }); }',
    ),
    silent(
      'the offset is assigned the sum with the page length',
      `${SHIFTED} ${UNTIL_EMPTY} await db('users').insert(list); offset = offset + list.length; }`,
    ),
    silent(
      'a while loop counts up to the page count',
      'let page = 1; while (page <= total) { await prisma.user.findMany({ skip: (page - 1) * 500, take: 500 }); page++; }',
    ),
  ],
  invalid: [
    reported(
      'the pass takes an item off a list',
      `${COUNTED} const id = ids.pop(); await prisma.user.findMany({ where: { id }, skip: page * 500, take: 500 }); }`,
    ),
    reported(
      'the pass takes the next value of an iterator',
      `const it = ids.values(); ${COUNTED} const id = it.next().value; await prisma.user.findMany({ where: { id }, skip: page * 500, take: 500 }); }`,
    ),
    reported(
      'the count comes from a function that may give a new one',
      'declare function left(): number; for (let page = 0; page < left(); page += 1) { await prisma.user.findMany({ skip: page * 500, take: 500 }); }',
    ),
    reported(
      'the number also picks one item',
      `${COUNTED} await prisma.user.findMany({ where: { id: ids[page] }, skip: page * 500, take: 500 }); }`,
    ),
    reported(
      'the number is also an id',
      `${COUNTED} await prisma.user.findMany({ where: { id: page }, skip: page * 500, take: 500 }); }`,
    ),
    reported(
      'the offset is not the number times the page size',
      `${COUNTED} await prisma.user.findMany({ skip: page * 7, take: 500 }); }`,
    ),
    reported(
      'the count grows in the loop',
      'let pages = 1; for (let page = 0; page < pages; page += 1) { await prisma.user.findMany({ skip: page * 500, take: 500 }); pages += 1; }',
    ),
    reported(
      'one row for each number',
      `${COUNTED} await prisma.user.findMany({ skip: page * 1, take: 1 }); }`,
    ),
  ],
});

tester.run('no-io-in-loop leaves a page written whole alone', ioInLoop, {
  valid: [
    silent(
      'the offset rises by the length of the page that is inserted',
      `${SHIFTED} ${UNTIL_EMPTY} await db('users').insert(list); offset += list.length; }`,
    ),
    silent(
      'the offset rises by the page size',
      `${SHIFTED} ${UNTIL_EMPTY} await db('users').insert(list); offset += 100; }`,
    ),
  ],
  invalid: [
    reported(
      'the offset is doubled',
      `${SHIFTED} ${UNTIL_EMPTY} await db('users').insert(list); offset *= 2; }`,
    ),
    reported(
      'the offset rises by another amount',
      `${SHIFTED} ${UNTIL_EMPTY} await db('users').insert(list); offset = offset + 7; }`,
    ),
    reported(
      'the page written whole was read for one picked item',
      "declare const tenants: string[]; let offset = 0; while (true) { const found = await prisma.user.findMany({ where: { tenant: tenants[offset] }, skip: offset, take: 100 }); if (found.length === 0) break; await db('users').insert(found); offset += 100; }",
    ),
    reported(
      'one row of the page is written',
      `${SHIFTED} ${UNTIL_EMPTY} await db('users').insert(list[0]); offset += list.length; }`,
    ),
    reported(
      'the pages never end on their size',
      `${SHIFTED} await db('users').insert(list); offset += list.length; }`,
    ),
  ],
});
