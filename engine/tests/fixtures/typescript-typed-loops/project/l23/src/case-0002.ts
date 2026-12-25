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
declare function planOf(row: unknown): string[];
declare function boundsOf(row: unknown): { from: number; to: number };
declare function use(...values: unknown[]): any;

export async function aStartComputedFromTheItem() {
  for (const row of rows) {
    const reached = planOf(row).length;
    const left = ids.slice(reached);
    await db('runs').where({ id: row.id }).update({ left });
  }
}

export async function aStartComputedFromTheItemInTwoSteps() {
  for (const row of rows) {
    const plan = planOf(row);
    const reached = plan.length;
    const left = ids.slice(reached).map((table) => ({ table }));
    await db('runs').where({ id: row.id }).update({ left });
  }
}

export async function aStartComputedInTheCall() {
  for (const row of rows) {
    const left = ids.slice(row.id.length);
    await db('runs').where({ id: row.id }).update({ left });
  }
}

export async function aStartAndAnEndComputedFromTheItem() {
  for (const row of rows) {
    const start = row.id.length;
    const left = ids.slice(start, start + 5);
    await db('runs').where({ id: row.id }).update({ left });
  }
}

export async function aRestOfTheListThatBelongsToTheItem() {
  for (const row of rows) {
    const left = planOf(row).slice(row.id.length);
    await db('runs').where({ id: row.id }).update({ left });
  }
}

export async function aStartComputedFromTheItemInACallback() {
  await Promise.all(
    rows.map(async (row) => {
      const left = ids.slice(planOf(row).length);
      await db('runs').where({ id: row.id }).update({ left });
    }),
  );
}

export async function aStartComputedFromAnItemThatIsTakenByItsNumber() {
  for (let i = 0; i < rows.length; i += 1) {
    const row = rows[i]!;
    const left = ids.slice(planOf(rows[i]).length);
    await db('runs').where({ id: row.id }).update({ left });
  }
}

export async function oneNumberOfAResultAsTheStartAndTheEnd() {
  for (const row of rows) {
    const { from } = boundsOf(row);
    const left = ids.slice(from, from + 5);
    await db('runs').where({ id: row.id }).update({ left });
  }
}

export async function twoLengthsOfOneResult() {
  for (const row of rows) {
    const plan = planOf(row);
    const left = ids.slice(plan.length, plan.length + 5);
    await db('runs').where({ id: row.id }).update({ left });
  }
}

export async function aSizeOfTheItemAsTheStart() {
  for (const row of rows) {
    const left = ids.slice(row.size());
    await db('runs').where({ id: row.id }).update({ left });
  }
}

export async function aStartThatIsSetAnewForEachItem() {
  let reached = 0;
  for (const row of rows) {
    reached = planOf(row).length;
    const left = ids.slice(reached);
    await db('runs').where({ id: row.id }).update({ left });
  }
  use(reached);
}
