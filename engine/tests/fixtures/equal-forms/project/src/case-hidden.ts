import { Task, type Cell, type Row } from './types';

const clock = {
  reads: 0,
  get now() {
    this.reads += 1;
    return this.reads;
  },
};
const sizes = { small: 1, large: 2 };
interface Live {
  get size(): number;
  name: string;
}
const textOf = (cell: Cell) => cell.text;

export const silentGetterOfReadonly = (tasks: Readonly<Task>[]) => tasks.filter((task) => task.visits > 0).some((task) => task.done);
export const silentGetterOfPick = (tasks: Pick<Task, 'visits' | 'done'>[]) => tasks.filter((task) => task.visits > 0).some((task) => task.done);
export const silentGetterOfOmit = (tasks: Omit<Task, 'id'>[]) => tasks.filter((task) => task.visits > 0).some((task) => task.done);
export const silentGetterOfPartial = (tasks: Partial<Task>[]) => tasks.filter((task) => task.visits === 0).some((task) => task.done);
export const silentGetterOfIntersection = (tasks: (Task & { visits: number })[]) => tasks.filter((task) => task.visits > 0).some((task) => task.done);
export const silentGetterTakenOut = (tasks: Readonly<Task>[]) => tasks.filter(({ visits }) => visits > 0).some((task) => task.done);
export const silentGetterByText = (rows: Row[]) => rows.filter((row) => row.rank < clock['now']).some((row) => row.open);
export const silentGetterByKey = (rows: Row[], live: Live, key: 'size' | 'name') =>
  rows.filter((row) => live[key] !== row.id).some((row) => row.open);
export const reportsFieldOfReadonly = (tasks: Readonly<Task>[]) => tasks.filter((task) => task.done).some((task) => task.id === '');
export const reportsFieldByKey = (rows: Row[], key: 'small' | 'large') => rows.filter((row) => row.rank < sizes[key]).some((row) => row.open);

export const silentEitherElement = (rows: Row[]) => rows.filter((row) => (row.cells[0] ?? row.cells[1]).key === '').some((row) => row.open);
export const silentChosenElement = (rows: Row[], other: boolean) =>
  rows.filter((row) => (other ? row.cells[0] : row.cells[1]).key === '').some((row) => row.open);
export const silentCheckedType = (rows: Row[]) => rows.filter((row) => (row.cells[0] satisfies Cell).key === '').some((row) => row.open);
export const silentEitherToFunction = (rows: Row[]) => rows.filter((row) => textOf(row.cells[0] ?? row.cells[1]) === '').some((row) => row.open);
export const silentNameOfName = (rows: Row[]) => {
  const first = rows[0];
  const again = first;
  return rows.filter((row) => row.id === again.id).some((row) => row.open);
};
export const silentWrittenName = (rows: Row[], start: Row) => {
  let last = start;
  last = rows[3];
  return rows.filter((row) => row.id === last.id).some((row) => row.open);
};
export const silentPickedByNumber = (rows: Row[]) => {
  const { 0: first } = rows;
  return rows.filter((row) => row.id === first.id).some((row) => row.open);
};
export const silentPickedLater = (rows: Row[], start: Row) => {
  let first = start;
  [first] = rows;
  return rows.filter((row) => row.id === first.id).some((row) => row.open);
};
export const silentDefaultElement = (rows: Row[], others: Row[]) => {
  const [first = others[0]] = rows;
  return rows.filter((row) => row.id === first.id).some((row) => row.open);
};
export const silentPromisedName = (rows: Row[]) => {
  let first!: Row;
  for (const row of rows) if (row.open) first = row;
  return rows.filter((row) => row.id === first.id).some((row) => row.open);
};
export const silentEmptyName = (rows: Row[]) => {
  let first: Row;
  const isFirst = (row: Row) => row.id === first.id;
  const found = rows.filter(isFirst).some((row) => row.open);
  first = rows[0];
  return found;
};
export const silentKeyInElement = (rows: Row[], tables: Record<string, number>[]) =>
  rows.filter((row) => row.id in tables[0]).some((row) => row.open);
export const silentOwnKeyOfElement = (rows: Row[], tables: Record<string, number>[]) =>
  rows.filter((row) => Object.hasOwn(tables[0], row.id)).some((row) => row.open);
export class Pane {
  current!: Row;
  start: Row = { id: '', rank: 0, open: false, tags: [], cells: [] };
  silentPromisedField(rows: Row[]) {
    return rows.filter((row) => row.id === this.current.id).some((row) => row.open);
  }
  reportsGivenField(rows: Row[]) {
    return rows.filter((row) => row.id === this.start.id).some((row) => row.open);
  }
}
export const reportsNameOfValue = (rows: Row[], start: Row) => {
  const first = start;
  const again = first ?? start;
  return rows.filter((row) => row.id === again.id).some((row) => row.open);
};
export const reportsLoopName = (rows: Row[], starts: Row[]) => {
  for (const start of starts) {
    if (rows.filter((row) => row.id === start.id).some((row) => row.open)) return start;
  }
  return undefined;
};
export const reportsOwnKey = (rows: Row[], table: Record<string, number>) => rows.filter((row) => Object.hasOwn(table, row.id)).some((row) => row.open);
export const silentNameGivenToItself = (rows: Row[]) => {
  let last = rows[0];
  for (const row of rows) last = row.open ? row : last;
  return rows.filter((row) => row.id === last.id).some((row) => row.open);
};
export const silentElementInField = (rows: Row[], others: Row[]) => {
  const held = { top: others[0] };
  return rows.filter((row) => row.id === held.top.id).some((row) => row.open);
};
