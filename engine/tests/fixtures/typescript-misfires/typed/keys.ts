export function nul(row: string, col: string, cells: Map<string, number>) {
  cells.set(`${row}\0${col}`, 1);
  cells.set(`${row}-${col}`, 1);
  cells.get(`${row}-${col}`);
}

export function tables(row: string, col: string, chosen: readonly string[]) {
  const rules = new Set(['a/b']);
  const picked = new Set(chosen);
  const types = new Set<string>();
  types.add(row);
  const empty = new Set<string>();
  const joined = new Set([`${row}/${col}`]);
  return [
    rules.has(`${row}/${col}`),
    picked.has(`${row}/${col}`),
    types.has(`${col}.${row}`),
    empty.has(`${col}.${row}`),
    joined.has(`${col}/${row}`),
  ];
}

declare function keyOf(row: string, col: string): string;

function local(row: string, col: string) {
  return `${row}-${col}`;
}

export function opaque(row: string, col: string) {
  const elsewhere = new Set<string>();
  elsewhere.add(keyOf(row, col));
  const helper = new Set<string>();
  helper.add(local(row, col));
  let written = '';
  written = `${row}-${col}`;
  const assigned = new Set<string>();
  assigned.add(written);
  const lent = new Set(['a-b']);
  fill(lent);
  return [
    elsewhere.has(`${row}-${col}`),
    helper.has(`${row}-${col}`),
    assigned.has(`${row}-${col}`),
    lent.has(`${row}-${col}`),
  ];
}

declare function fill(set: Set<string>): void;

type Flags = Map<string, boolean>;
type Owner = { key: string };

export function step(flags: Flags, owner: Owner, field: string) {
  const key = `${String(owner.key)}.${field}`;
  flags.set(key, true);
  return { key };
}

export function roots(flags: Flags) {
  return [...flags].map(([key]) => key.split('.')[0]);
}

type Marks = Map<string, boolean>;

export function pair(marks: Marks, owner: Owner, field: string) {
  const key = `${owner.key}.${field}`;
  marks.set(key, true);
  return [key];
}

export function pairs(marks: Marks) {
  for (const key of marks.keys()) {
    key.split('.');
  }
}

export function unread(flags: Flags, owner: Owner, field: string) {
  const key = `${owner.key}/${field}`;
  flags.set(key, true);
  return { key };
}

const seen = new Map<string, boolean>();

export function localStep(owner: Owner, field: string) {
  const key = `${owner.key}.${field}`;
  seen.set(key, true);
  return { key };
}

export function lastSteps() {
  for (const key of seen.keys()) {
    key.split('.');
  }
}

export function filled(owner: Owner, field: string) {
  const all: Flags = new Map();
  step(all, owner, field);
  return roots(all);
}

export function unrelated(users: Flags, orders: Flags, owner: Owner, field: string) {
  const key = `${owner.key}-${field}`;
  orders.set(key, true);
  for (const user of users.keys()) {
    user.split('-');
  }
  return { key };
}

export function values(texts: Map<string, string>, owner: Owner, field: string) {
  const key = `${owner.key}.${field}`;
  texts.set(key, 'x');
  texts.forEach((value) => value.split('.'));
  return { key };
}
