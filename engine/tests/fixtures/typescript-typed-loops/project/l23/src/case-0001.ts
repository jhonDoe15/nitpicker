const db = knex({ client: 'pg' });
declare const rows: {
  id: string;
  from: number;
  to: number;
  first(): number;
  last(): number;
  size(): number;
}[];
declare const ids: string[];
declare const pages: number[];
declare const ranges: Map<string, [number, number]>;
declare const total: number;
declare function planOf(row: unknown): string[];
declare function startOf(page: number): number;
declare function rangeOf(row: unknown): [number, number];
declare function boundsOf(row: unknown): { from: number; to: number };
declare function spanOf(row: unknown): { start: number; length: number };

export async function aStartThatTheForLoopCountsUp() {
  for (let i = 0; i < total; i += 500) {
    const part = ids.slice(i, i + 500);
    await db('users').whereIn('id', part).del();
  }
}

export async function aStartThatAWhileLoopRaises() {
  let start = 0;
  while (start < total) {
    const part = ids.slice(start, start + 500);
    await db('users').whereIn('id', part).del();
    start += 500;
  }
}

export async function aStartThatTakesOverTheEnd() {
  let start = 0;
  for (const row of rows) {
    const end = start + planOf(row).length;
    const part = ids.slice(start, end);
    await db('users').whereIn('id', part).del();
    start = end;
  }
}

export async function aStartComputedFromTheIndexOfThePass() {
  await Promise.all(
    rows.map(async (row, page) => {
      const start = startOf(page);
      const part = ids.slice(start, start + 500);
      await db('users').whereIn('id', part).del();
    }),
  );
}

export async function aStartComputedFromTheNumberOfAPage() {
  for (const page of pages) {
    const part = ids.slice(startOf(page), startOf(page + 1));
    await db('users').whereIn('id', part).del();
  }
}

export async function anEndThatAFunctionOfTheCounterGives() {
  for (let i = 0; i < pages.length; i += 1) {
    const part = ids.slice(startOf(i), Math.min(startOf(i + 1), total));
    await db('users').whereIn('id', part).del();
  }
}

export async function anItemThatHoldsItsOwnStartAndEnd() {
  for (const row of rows) {
    const part = ids.slice(row.from, Number(row.to));
    await db('users').whereIn('id', part).del();
  }
}

export async function aRangeThatIsLookedUpForTheItem() {
  for (const id of ranges.keys()) {
    const [from, to] = ranges.get(id)!;
    const part = ids.slice(from, to);
    await db('users').whereIn('id', part).del();
  }
}

export async function aRangeThatAFunctionGivesForTheItem() {
  for (const row of rows) {
    const [from, to] = rangeOf(row);
    const part = ids.slice(from, to);
    await db('users').whereIn('id', part).del();
  }
}

export async function aRangeWithNamesThatAFunctionGivesForTheItem() {
  for (const row of rows) {
    const { from, to } = boundsOf(row);
    const part = ids.slice(from, Math.min(to, total));
    await db('users').whereIn('id', part).del();
  }
}

export async function aRangeThatAFunctionGivesForTheItemInOneValue() {
  for (const row of rows) {
    const range = boundsOf(row);
    const part = ids.slice(range.from, range.to);
    await db('users').whereIn('id', part).del();
  }
}

export async function aRangeThatAFunctionGivesAsAStartAndALength() {
  for (const row of rows) {
    const range = spanOf(row);
    const part = ids.slice(range.start, range.start + range.length);
    await db('users').whereIn('id', part).del();
  }
}

export async function aStartAndAnEndThatMethodsOfTheItemGive() {
  for (const row of rows) {
    const part = ids.slice(row.first(), row.last());
    await db('users').whereIn('id', part).del();
  }
}

export async function aStartAfterWhatIsAlreadyDone() {
  const done: string[] = [];
  for (const row of rows) {
    const part = ids.slice(done.length, done.length + 500);
    await db('users').whereIn('id', part).del();
    done.push(...part);
  }
}

export async function theLastItemsOfAChunk() {
  for (const some of rows.map(planOf)) {
    const end = some.length;
    const part = some.slice(end - 500, end);
    await db('users').whereIn('id', part).del();
  }
}
