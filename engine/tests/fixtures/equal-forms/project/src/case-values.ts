import type { Cell, Row } from './types';

type Cents = number & { readonly __brand: 'cents' };
type RowId = string & { readonly __brand: 'row' };
interface Blank {}
interface Printed {
  toString(): string;
}
interface Pattern extends RegExp {
  label: string;
}
interface Environment {
  [name: string]: string | undefined;
}
declare const process: { env: Environment };

export const silentBrandedNumber = (rows: { cents: Cents }[], cents: Cents) => rows.map((row) => row.cents).includes(cents);
export const silentAnyValue = (rows: { value: {} }[], value: {}) => rows.map((row) => row.value).includes(value);
export const silentPrintedValue = (rows: { value: Printed }[], value: Printed) => rows.map((row) => row.value).includes(value);
export const silentBrandedInSet = (cents: Cents[], known: Set<Cents>) => cents.filter((cent) => [...known].some((value) => value === cent));
export const silentAnyInMap = (values: {}[], known: Map<{}, number>) => values.filter((value) => [...known.keys()].some((key) => key === value));
export const reportsKeyThatCanBeMissing = (rows: { name?: string }[], names: string[]) => rows.map((row) => row.name).includes(names[0]);
export const reportsBrandedText = (rows: { id: RowId }[], id: RowId) => rows.map((row) => row.id).includes(id);
export const reportsObjectKey = (rows: { first: Cell }[], cell: Cell) => rows.map((row) => row.first).includes(cell);

export class Grid {
  private readonly made: Cell[] = new Array<Cell>(9);
  private written: Cell[] = [];
  private given: Cell[] = [];
  private emptied: Cell[] = [];
  put(at: number, cell: Cell) {
    this.written[at] = cell;
    this.given = Array(at);
    this.emptied.push(cell);
    this.emptied.length = 0;
  }
  silentMadeField() {
    return this.made.filter((cell) => cell.key !== '').at(-1);
  }
  silentWrittenField() {
    return this.written.filter((cell) => cell.key !== '').find((cell) => cell.text === '');
  }
  silentGivenField() {
    return this.given.filter((cell) => cell.key !== '').pop();
  }
  reportsEmptiedField() {
    return this.emptied.filter((cell) => cell.key !== '').at(-1);
  }
}
const cellsOf = (count: number): Cell[] => new Array<Cell>(count);
export const silentMadeByFunction = (count: number) => cellsOf(count).filter((cell) => cell.key !== '').at(-1);
export const silentMadeSometimes = (count: number, isBig: boolean) => {
  const cells: Cell[] = isBig ? new Array<Cell>(count) : [];
  return cells.filter((cell) => cell.key !== '').at(-1);
};
export const silentWrittenMember = (page: { shown: Cell[] }, at: number) => {
  page.shown[at] = { key: '', text: '' };
  return page.shown.filter((cell) => cell.key !== '').pop();
};
export const silentOtherName = (cells: Cell[]) => {
  const same = cells;
  delete cells[0];
  return same.filter((cell) => cell.key !== '').at(-1);
};
export const silentCopyOfHoles = (count: number) => {
  const cells = new Array<Cell>(count);
  return cells.slice(1).filter((cell) => cell.key !== '').at(-1);
};
export const reportsFilledList = (count: number, cell: Cell) => {
  let cells = new Array<Cell>(count).fill(cell);
  cells = cells.slice(1);
  return cells.filter((other) => other.key !== '').at(-1);
};

export const silentKeysOfAnything = (names: string[], value: {}) => names.filter((name) => Object.keys(value).includes(name));
export const silentKeysOfBlank = (names: string[], value: Blank) => names.filter((name) => Object.keys(value).includes(name));
export const silentKeysOfPickedError = (names: string[], error: Pick<Error, 'message'>) => names.filter((name) => Object.keys(error).includes(name));
export const silentKeysOfPattern = (names: string[], pattern: Pattern) => names.filter((name) => Object.keys(pattern).includes(name));
export const silentKeysOfCreated = (names: string[]) => {
  const table: Record<string, number> = Object.create(null, { hidden: { value: 1 } });
  return names.filter((name) => Object.keys(table).includes(name));
};
export const silentKeyByOtherName = (names: string[], table: Record<string, number>) => {
  const same = table;
  Object.defineProperty(same, 'hidden', { value: 1 });
  return names.filter((name) => Object.keys(table).includes(name));
};
export const silentKeysOfEnvironment = (names: string[]) => names.filter((name) => Object.keys(process.env).includes(name));
export const silentKeysOfNamedEnvironment = (names: string[]) => {
  const env = process.env;
  return names.filter((name) => Object.keys(env).includes(name));
};
export const reportsKeysOrNone = (names: string[], table?: Record<string, number>) => names.filter((name) => Object.keys(table ?? {}).includes(name));
export const reportsKeysOfBareTable = (names: string[]) => {
  const table: Record<string, number> = Object.create(null);
  return names.filter((name) => Object.keys(table).includes(name));
};
export const reportsKeysOfReadonly = (names: string[], row: Readonly<Row>) => names.filter((name) => Object.keys(row).includes(name));

export const reportsChosenKey = (rows: Row[], isFirst: boolean) => rows.map((row) => row.id).includes(isFirst ? 'a' : 'b');
export const reportsKeyOrOther = (rows: Row[], name: string | undefined, other: string) => rows.map((row) => row.id).includes(name ?? other);
export const reportsEitherSet = (names: string[], some: Set<string> | undefined, all: Set<string>) =>
  names.filter((name) => [...(some ?? all)].includes(name));
