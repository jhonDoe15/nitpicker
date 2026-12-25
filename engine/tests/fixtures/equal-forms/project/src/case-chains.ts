import type { Cell, Row, Shape, Task } from './types';

const LIMIT = 3;
const isOpen = (row: Row) => row.open;
const isHigh = (row: Row) => row.rank > LIMIT;
function hasTag(row: Row): boolean {
  return row.tags.includes('new');
}
function isShown(row: Row): boolean {
  return isOpen(row) && !hasTag(row);
}

export const reportsFilterSome = (rows: Row[], id: string) => rows.filter((row) => row.open).some((row) => row.id === id);
export const reportsFilterEvery = (rows: Row[]) => rows.filter((row) => row.open).every((row) => row.rank > 1);
export const reportsFilterFind = (rows: Row[], id: string) => rows.filter((row) => row.open).find((row) => row.id === id);
export const reportsFilterAtLast = (rows: Row[]) => rows.filter((row) => row.open).at(-1);
export const reportsFilterPop = (rows: Row[]) => rows.filter((row) => row.open).pop();
export const reportsMapIncludes = (rows: Row[], id: string) => rows.map((row) => row.id).includes(id);
export const reportsMapSome = (rows: Row[], id: string) => rows.map((row) => row.id).some((key) => key === id);
export const reportsMapSomeBoolean = (rows: Row[]) => rows.map((row) => row.open && row.rank > 1).some(Boolean);
export const reportsMapEveryBoolean = (rows: Row[]) => rows.map((row) => row.open).every(Boolean);
export const reportsSliceReverseFind = (rows: Row[]) => rows.slice().reverse().find((row) => row.open);
export const reportsSpreadReverseFind = (rows: Row[]) => [...rows].reverse().find((row) => row.open);
export const reportsToReversedFind = (rows: Row[]) => rows.toReversed().find((row) => row.open);
export const reportsFromReverseFind = (rows: Row[]) => Array.from(rows).reverse().find((row) => row.open);

export const reportsNamedCallbacks = (rows: Row[]) => rows.filter(isOpen).some(isHigh);
export const reportsFunctionThroughFunctions = (rows: Row[]) => rows.filter(isShown).some(hasTag);
export const reportsReadonlyList = (rows: readonly Row[], id: string) => rows.filter((row) => row.open).some((row) => row.id === id);
export const reportsOptionalList = (rows: Row[] | undefined, id: string) => rows?.filter((row) => row.open).some((row) => row.id === id);
export const reportsBlockWithOneReturn = (rows: Row[]) =>
  rows
    .filter((row) => {
      return row.open;
    })
    .some((row) => row.rank === 1);
export const reportsFunctionExpression = (rows: Row[]) =>
  rows.filter(function (row) {
    return row.open;
  }).some((row) => row.rank === 1);
export const reportsIndexOfFirstCallback = (rows: Row[]) => rows.filter((row, at) => row.rank > at).some((row) => row.open);
export const reportsSetLookup = (rows: Row[], hidden: Set<string>) => rows.filter((row) => !hidden.has(row.id)).some((row) => row.open);
export const reportsTextReads = (rows: Row[], word: string) =>
  rows.filter((row) => row.id.toLowerCase().startsWith(word)).some((row) => /^[a-z]+$/u.test(row.id));
export const reportsOptionalRead = (rows: Row[], id: string) => rows.filter((row) => row.owner?.id === id).some((row) => row.open);
export const reportsCheckedRead = (rows: Row[]) => rows.filter((row) => row.owner !== undefined && row.owner.name === '').some((row) => row.open);
export const reportsInnerQuestion = (rows: Row[], key: string) =>
  rows.filter((row) => row.cells.some((cell) => cell.key === key)).some((row) => row.open);
export const reportsDestructuredElement = (rows: Row[]) => rows.filter(({ open }) => open).some(({ rank }) => rank > 2);
export const reportsIncludesOfUnion = (shapes: Shape[], kind: Shape['kind']) => shapes.map((shape) => shape.kind).includes(kind);
export const reportsIncludesOfNumberLiteral = (rows: Row[]) => rows.map((row) => row.rank).includes(3);
export const reportsListOfMember = (row: Row, key: string) => row.cells.map((cell) => cell.key).includes(key);
export const reportsListOfCall = (load: () => Row[]) => load().filter((row) => row.open).some((row) => row.rank === 1);
export const reportsLastOfThreeSteps = (rows: Row[]) =>
  rows.filter((row) => row.open).filter((row) => row.rank > 1).some((row) => row.id === '');
export const reportsThrowingReverse = (rows: Row[]) => [...rows].reverse().find((row) => row.owner!.name === '');
export const reportsFieldOfClass = (tasks: Task[]) => tasks.filter((task) => task.done).some((task) => task.id === '');

export const silentAlreadyOneStep = (rows: Row[]) => rows.some((row) => row.open && row.rank > 1);
export const silentListIsUsed = (rows: Row[]) => rows.filter((row) => row.open).map((row) => row.id);
export const silentFirstByIndex = (rows: Row[]) => rows.filter((row) => row.open).at(0);
export const silentIndexOfSecond = (rows: Row[]) => rows.filter((row) => row.open).some((row, at) => row.rank === at);
export const silentListOfSecond = (rows: Row[]) => rows.filter((row) => row.open).some((row, at, all) => all.length === row.rank);
export const silentFindIndex = (rows: Row[]) => rows.filter((row) => row.open).findIndex((row) => row.rank === 1);
export const silentReverseInPlace = (rows: Row[]) => rows.reverse().find((row) => row.open);
export const silentNumberCanBeNaN = (rows: Row[], rank: number) => rows.map((row) => row.rank).includes(rank);
export const silentUndefinedKey = (rows: Row[], id: string | undefined) => rows.map((row) => row.owner?.id).includes(id);
export const silentWrittenList = (id: string) => ['a', 'b'].map((key) => key + '!').includes(id);
export const silentFilterOnString = (rows: { filter(test: (row: Row) => boolean): Row[] }) => rows.filter((row) => row.open).some((row) => row.rank === 1);
export const silentSecondArgument = (rows: Row[], self: object) => rows.filter((row) => row.open, self).some((row) => row.rank === 1);
export const silentUsesValueTwice = (rows: Row[]) => rows.map((row) => row.id.trim()).some((id) => id === 'a' || id === 'b');
export const silentCells = (cells: Cell[]) => cells.length;
