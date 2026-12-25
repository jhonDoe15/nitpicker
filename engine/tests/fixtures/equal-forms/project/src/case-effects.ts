import { isKnown, report, type Cell, type Row, type Shape, type Task } from './types';

let seen = 0;
const NAMES = ['open', 'done'];
const isLoud = (row: Row) => {
  report(row.id);
  return row.open;
};
let isPicked = (row: Row) => row.open;
export function choose(next: (row: Row) => boolean) {
  isPicked = next;
}
const isText = (value: unknown): value is string => typeof value === 'string';

export const silentUnreadFunction = (rows: Row[]) => rows.filter((row) => isKnown(row.id)).some((row) => row.open);
export const silentUnreadSecond = (rows: Row[]) => rows.filter((row) => row.open).some((row) => isKnown(row.id));
export const silentPassedFunction = (rows: Row[], test: (row: Row) => boolean) => rows.filter(test).some((row) => row.open);
export const silentLoudFunction = (rows: Row[]) => rows.filter(isLoud).some((row) => row.open);
export const silentReassignedFunction = (rows: Row[]) => rows.filter(isPicked).some((row) => row.rank === 1);
export const silentCounter = (rows: Row[]) => rows.filter((row) => row.rank > seen++).some((row) => row.open);
export const silentAssignment = (rows: Row[]) => rows.filter((row) => (row.open = true)).some((row) => row.rank === 1);
export const silentGetter = (tasks: Task[]) => tasks.filter((task) => task.visits > 1).some((task) => task.done);
export const silentMethodOfClass = (tasks: Task[]) => tasks.filter((task) => task.isLate()).some((task) => task.done);
export const silentClock = (rows: Row[]) => rows.filter((row) => row.rank > Date.now()).some((row) => row.open);
export const silentRandom = (rows: Row[]) => rows.filter((row) => row.rank > Math.random()).some((row) => row.open);
export const silentPosition = (rows: Row[]) => rows.filter((row) => /a/g.test(row.id)).some((row) => row.open);
export const silentPatternInName = (rows: Row[], pattern: RegExp) => rows.filter((row) => pattern.test(row.id)).some((row) => row.open);
export const silentAssertedRead = (rows: Row[]) => rows.filter((row) => row.owner!.name === '').some((row) => row.open);
export const reportsAssertedSecond = (rows: Row[]) => rows.filter((row) => row.open).some((row) => row.owner!.name === '');
export const reportsElementInSecond = (rows: Row[]) => rows.filter((row) => row.open).some((row) => row.cells[0].key === '');
export const silentSecondChangesFirst = (rows: Row[]) => rows.filter((row) => row.open).some((row) => (row.open = false));
export const silentElementRead = (rows: Row[]) => rows.filter((row) => row.cells[0].key === '').some((row) => row.open);
export const silentElementByName = (rows: Row[]) => {
  const first = rows[0];
  return rows.filter((row) => row.id === first.id).some((row) => row.open);
};
export const silentPickedElement = (rows: Row[]) => {
  const [first] = rows;
  return rows.filter((row) => row.id === first.id).some((row) => row.open);
};
export const silentShortCircuitRead = (rows: Row[]) => rows.filter((row) => row.owner?.name.length === 1).some((row) => row.open);
const first = (cells: Cell[]): Cell => cells[0];
const isBlank = (cell: Cell) => cell.text === '';
export const silentElementFromFunction = (rows: Row[]) => rows.filter((row) => first(row.cells).key === '').some((row) => row.open);
export const silentElementToFunction = (rows: Row[]) => rows.filter((row) => isBlank(row.cells[0])).some((row) => row.open);
export const silentAssertedToFunction = (rows: Row[], cell?: Cell) => rows.filter(() => isBlank(cell!)).some((row) => row.open);
export const silentAny = (rows: any[]) => rows.filter((row) => row.open).some((row) => row.id === '');
export const silentUnknownCompare = (values: { size: object }[]) => values.filter((value) => `${value.size}` === '').some((value) => value.size === null);
export const silentParse = (rows: Row[]) => rows.map((row) => JSON.parse(row.id)).includes('a');
export const silentThrowingConversion = (rows: Row[]) => rows.map((row) => row.id.repeat(row.rank)).includes('a');
export const silentAwaiting = (rows: Row[]) => rows.filter(async (row) => row.open).some((row) => row.rank === 1);
export const silentDefault = (rows: Row[]) => rows.filter(({ rank = seen++ }) => rank > 1).some((row) => row.open);
export const silentNewValue = (rows: Row[]) => rows.map((row) => new URL(row.id).host).includes('a');
export const silentKeyIsCall = (rows: Row[], next: () => string) => rows.map((row) => row.id).includes(next());
export const silentReverseChangesList = (rows: Row[]) => [...rows].reverse().find((row) => rows.push(row) > 3);
export const silentArgumentsObject = (rows: Row[]) =>
  rows.filter((row) => row.open).some(function (row) {
    return arguments.length > row.rank;
  });

export const silentNarrowsText = (values: (string | number)[]) => values.filter(isText).find((value) => value.length > 1);
export const silentNarrowsByKind = (shapes: Shape[]) => shapes.filter((shape) => shape.kind === 'circle').find((shape) => shape.radius > 1);
export const silentNarrowsMissing = (rows: (Row | null)[]) => rows.filter((row) => row !== null).find((row) => row.open);
export const reportsNarrowedQuestion = (rows: (Row | null)[]) => rows.filter((row) => row !== null).some((row) => row.open);

export const silentElementCanBeUndefined = (values: (string | undefined)[]) => values.filter((value) => value !== 'a').find((value) => value !== 'b');
export const silentListWithHoles = () => {
  const ranks: number[] = new Array<number>(5);
  return ranks.filter((rank) => rank !== 1).find((rank) => rank !== 2);
};
export const silentHoleByIndex = (at: number) => {
  const ranks: number[] = [];
  ranks[at] = 1;
  return ranks.filter((rank) => rank !== 1).at(-1);
};
export const silentHoleByLength = (ranks: number[]) => {
  ranks.length = 9;
  return ranks.filter((rank) => rank !== 1).at(-1);
};
export const reportsHolesDoNotMatterForSome = (at: number) => {
  const ranks: number[] = [];
  ranks[at] = 1;
  return ranks.filter((rank) => rank !== 1).some((rank) => rank !== 2);
};
export const silentShortNames = (id: string) => NAMES.filter((name) => name !== 'done').some((name) => name === id);
export const silentTuple = (pair: [string, string], id: string) => pair.map((name) => name.trim()).includes(id);
