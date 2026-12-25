import type { Cell, Row } from './types';

declare namespace NodeJS {
  interface ProcessEnv {
    [name: string]: string | undefined;
  }
}
type Named = { (): void; label: string };
type Table = Record<string, Row>;
const isOpen = (row: Row) => row.open;
const pick = (table: Table) => (id: string) => table[id];
const plain = (id: string): Row => ({ id, rank: 0, open: false, tags: [], cells: [] });
const lastOf = (rows: Row[]): Row => {
  const at = rows.length - 1;
  return rows[at];
};

export const silentMappedElements = (ids: string[], table: Table) => ids.map((id) => table[id]).filter((row) => row.open).some((row) => row.rank > 1);
export const silentNamedElements = (ids: string[], table: Table) => {
  const rows = ids.map((id) => table[id]);
  return rows.filter((row) => row.open).some((row) => row.rank > 1);
};
export const silentAssertedElements = (ids: string[], byId: Map<string, Row>) => ids.map((id) => byId.get(id)!).filter((row) => row.open).at(-1);
export const silentCastElements = (ids: string[], byId: Map<string, Row>) => ids.map((id) => byId.get(id) as Row).map((row) => row.id).includes('a');
export const silentElementsOfNamedTest = (ids: string[], table: Table) => ids.map((id) => table[id]).filter(isOpen).some((row) => row.rank > 1);
export const silentElementsTakenApart = (ids: string[], table: Table) => ids.map((id) => table[id]).filter(({ open }) => open).some((row) => row.rank > 1);
export const silentElementsOfBlock = (ids: string[], table: Table) =>
  ids
    .map((id) => {
      const row = table[id];
      return row;
    })
    .slice(1)
    .filter((row) => row.open)
    .some((row) => row.rank > 1);
export const silentPushedElements = (ids: string[], table: Table) => {
  const rows: Row[] = [];
  for (const id of ids) rows.push(table[id]);
  return rows.filter((row) => row.open).some((row) => row.rank > 1);
};
export const silentWrittenElements = (rows: Row[], others: Row[]) => {
  const all = [...rows, others[0]];
  return all.filter((row) => row.open).some((row) => row.rank > 1);
};
export const silentLoopOverElements = (rows: Row[], ids: string[], table: Table) => {
  for (const wanted of ids.map((id) => table[id])) {
    if (rows.filter((row) => row.id === wanted.id).some((row) => row.open)) return wanted;
  }
  return undefined;
};
export const silentElementOfBlockFunction = (rows: Row[]) => rows.filter((row) => row.id === lastOf(rows).id).some((row) => row.open);
export const reportsElementsMadeHere = (ids: string[]) => ids.map((id) => plain(id)).filter((row) => row.open).some((row) => row.rank > 1);
export const reportsElementsCheckedFirst = (ids: string[], table: Table) =>
  ids.map((id) => table[id]).filter(Boolean).filter((row) => row.open).some((row) => row.rank > 1);
export const reportsElementsComparedFirst = (ids: string[], table: Table) =>
  ids.map((id) => table[id]).filter((row) => row !== undefined).filter((row) => row.open).some((row) => row.rank > 1);
export const reportsTestThatAllowsMissing = (ids: string[], table: Table) => ids.map((id) => table[id]).filter(Boolean).at(-1);
export const reportsPushedRows = (ids: string[]) => {
  const rows: Row[] = [];
  for (const id of ids) rows.push(plain(id));
  return rows.filter((row) => row.open).at(-1);
};
export const reportsReadRows = (lines: string[], first: { value: Row }, others: Row[]) => {
  const rows: Row[] = [];
  first.value = others[0];
  for (const line of lines) {
    const { value } = JSON.parse(line) as { value: Row };
    rows.push(value, JSON.parse(line) as Row);
  }
  return rows.filter((row) => row.open).at(-1);
};
export const reportsJoinedTexts = (text: string) => {
  const words: string[] = [];
  let word = '';
  for (let at = 0; at < text.length; at += 1) {
    word += text[at];
    if (text[at] === ' ') words.push(word);
  }
  return words.filter((one) => one.length > 1).at(-1);
};
export const silentUnreadMaker = (ids: string[], table: Table) => ids.map(pick(table)).filter((row) => row.open).findIndex((row) => row.rank > 1);

export const silentHolesByDefault = (count: number, cells: Cell[] = new Array<Cell>(count)) => cells.filter((cell) => cell.key !== '').at(-1);
export class Shelf {
  private readonly made: Cell[] = new Array<Cell>(9);
  private readonly full: Cell[] = [];
  first!: Row;
  private make(count: number): Cell[] {
    return new Array<Cell>(count);
  }
  private copy(): Cell[] {
    return this.full.slice();
  }
  silentHolesTakenOut() {
    const { made } = this;
    return made.filter((cell) => cell.key !== '').at(-1);
  }
  silentHolesRenamed() {
    const { made: cells } = this;
    return cells.filter((cell) => cell.key !== '').at(-1);
  }
  silentHolesOfMethod() {
    return this.make(4).filter((cell) => cell.key !== '').at(-1);
  }
  reportsCopyOfMethod() {
    return this.copy().filter((cell) => cell.key !== '').at(-1);
  }
  reportsTakenOut() {
    const { full } = this;
    return full.filter((cell) => cell.key !== '').at(-1);
  }
}
function build(count: number): Cell[] {
  const cells = new Array<Cell>(count);
  cells[0] = { key: '', text: '' };
  return cells;
}
export const silentHolesOfBlockFunction = () => build(4).filter((cell) => cell.key !== '').at(-1);

export const silentReadonlyEnvironment = (names: string[], env: Readonly<NodeJS.ProcessEnv>) => names.filter((name) => Object.keys(env).includes(name));
export const silentPartialEnvironment = (names: string[], env: Partial<NodeJS.ProcessEnv>) => names.filter((name) => Object.keys(env).includes(name));
export const silentReadonlyFunction = (names: string[], named: Readonly<Named>) => names.filter((name) => Object.keys(named).includes(name));
export const silentObjectValue = (rows: { value: Object }[], value: Object) => rows.map((row) => row.value).includes(value);

export const reportsFieldOfItem = (rows: Row[], item: { name: string }, names: string[]) => {
  const other = { name: names[0] };
  return other.name === '' || rows.map((row) => row.id).includes(item.name);
};
export const reportsElementOfDenseList = (rows: Row[], ids: string[]) => rows.map((row) => row.id).includes(ids[0]);
export const silentElementInHoles = (ids: string[], count: number) => {
  const cells = new Array<Cell>(count);
  return cells.map((cell) => cell.key).includes(ids[0]);
};

type Lists = Row[][];
export const silentFlattenedElement = (lists: Lists) => lists.flatMap((list) => [list[0]]).filter((row) => row.open).some((row) => row.rank > 1);
export const silentFlattenedChoice = (lists: Lists) =>
  lists.flatMap((list) => (list.length > 0 ? [list[0], list[1]] : [])).filter((row) => row.open).some((row) => row.rank > 1);
export const silentFlattenedName = (lists: Lists) =>
  lists
    .flatMap((list) => {
      const one = list[0];
      return [one];
    })
    .filter((row) => row.open)
    .at(-1);
export const silentFlat = (lists: Lists) => lists.map((list) => [list[0]]).flat().filter((row) => row.open).at(-1);
export const silentFlatOfName = (lists: Lists) => {
  const pairs = lists.map((list) => [list[0]]);
  return pairs.flatMap((pair) => pair).filter((row) => row.open).at(-1);
};
export const silentFlatOfPushed = (lists: Lists) => {
  const pairs: Lists = [];
  for (const list of lists) pairs.push([list[0]]);
  return pairs.flat().filter((row) => row.open).at(-1);
};
export const silentJoinedElement = (rows: Row[], others: Row[]) => rows.concat(others[0]).filter((row) => row.open).some((row) => row.rank > 1);
export const silentReducedElements = (lists: Lists) =>
  lists.reduce<Row[]>((all, list) => [...all, list[0]], []).filter((row) => row.open).at(-1);
export const silentReducedPushes = (lists: Lists) =>
  lists
    .reduce<Row[]>((all, list) => {
      all.push(list[0]);
      return all;
    }, [])
    .filter((row) => row.open)
    .at(-1);
export const silentReducedFromMissing = (ids: string[], table: Table) =>
  ids.map((id) => table[id]).reduce<Row[]>((all, row) => [...all, row], []).filter((row) => row.open).at(-1);
export const silentSpreadPush = (rows: Row[], others: Row[]) => {
  const all = rows.slice();
  all.push(...[others[0]]);
  return all.filter((row) => row.open).at(-1);
};
export const silentSplicedElement = (rows: Row[], others: Row[]) => {
  const all = rows.slice();
  all.splice(0, 0, others[0]);
  return all.filter((row) => row.open).at(-1);
};
export const silentArrayOf = (rows: Row[]) => Array.of(rows[0], rows[1]).filter((row) => row.open).at(-1);
export const silentCopiedSet = (rows: Row[]) => [...new Set([rows[0], rows[1]])].filter((row) => row.open).at(-1);
export const reportsFlattenedField = (groups: { rows: Row[] }[]) => groups.flatMap((group) => group.rows).filter((row) => row.open).some((row) => row.rank > 1);
export const reportsFlattenedPairs = (rows: Row[]) => rows.flatMap((row) => [row, row]).filter((row) => row.open).some((row) => row.rank > 1);
export const reportsFlat = (lists: Lists) => lists.flat().filter((row) => row.open).some((row) => row.rank > 1);
export const reportsJoinedLists = (rows: Row[], others: Row[]) => rows.concat(others, [plain('a')]).filter((row) => row.open).some((row) => row.rank > 1);
export const reportsReducedLists = (lists: Lists) =>
  lists.reduce<Row[]>((all, list) => [...all, ...list], []).filter((row) => row.open).some((row) => row.rank > 1);
export const reportsSpreadPush = (rows: Row[], others: Row[]) => {
  const all = rows.slice();
  all.push(...others);
  return all.filter((row) => row.open).some((row) => row.rank > 1);
};
export const silentElementsNotNull = (ids: string[], table: Table) =>
  ids.map((id) => table[id]).filter((row) => row !== null).filter((row) => row.open).some((row) => row.rank > 1);
export const silentWrittenNotNull = (rows: (Row | null)[]) =>
  [rows[0], rows[1]].filter((row) => row !== null).filter((row) => row.open).at(-1);
export const silentFlatTwice = (lists: Lists) => lists.map((list) => [[list[0]]]).flat().flat().filter((row) => row.open).at(-1);
export const reportsElementsLooselyNotNull = (ids: string[], table: Table) =>
  ids.map((id) => table[id]).filter((row) => row != null).filter((row) => row.open).some((row) => row.rank > 1);
export const reportsParameterNotNull = (rows: (Row | null)[]) => rows.filter((row) => row !== null).filter((row) => row.open).at(-1);
