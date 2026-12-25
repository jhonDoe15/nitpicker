import type { Ids } from './values';

export interface Row {
  ids: Ids;
  title: string;
  inner: { rows: Row[]; names?: readonly string[] };
  read(): string[];
}
export interface Extended extends Row {
  own: string;
}
export interface Hiding extends Row {
  ids: string;
}
export type Joined = { first: string } & Row;
export type Kept = Readonly<Partial<Pick<Row, 'ids' | 'title'>>>;
export type Tables = Record<string, string[]>;
export type Texts = Record<string, string>;
export type Indexed = { title: string; [name: string]: string | string[] };
export type Lists = { title: string; [name: string]: string[] | string };
export type Loop = { next: Loop };
export type Either = Row | { ids: string };

export const row: Row = read();
export const rows: Row[] = [];
export const table: Tables = {};

export function reportOf(text: string): Row {
  const title = text.split(' ')[0];
  return { ids: [], title, inner: { rows: [] }, read: () => [] };
}
export function cutOf(text: string): Row {
  const ids = text.split(' ');
  return { ids, title: text, inner: { rows: [] }, read: () => [] };
}
export function cutHere(text: string): Row {
  return { ids: text.split(' '), title: text, inner: { rows: [] }, read: () => [] };
}
export async function loaded(): Promise<{ ids: string[]; title: string }> {
  return { ids: [], title: '' };
}
export const written = (name: string) => ({ ids: [name], title: name });

export type Replaced = Omit<Row, 'ids' | 'title'> & { ids: string };
export type Chosen = Pick<Row, 'title'> & { ids: string };
export type Without = { ids: string } & Omit<Row, 'ids'>;
export type Rest = Omit<Row, 'title'>;
export type Unknown<Keys extends string> = Omit<Row, Keys>;
export type Text = string;
export type Keyed<Key, Value> = { key: Key; ids: Value[] };
export type Paired = { ids: [string, string] };
interface Common {
  ids?: string;
}
interface First extends Common {}
interface Second extends Common {}
export type Both = First & Second;

export function cutThrough(text: string): Row {
  const lines = text.split(' ');
  return { ids: lines.map((line) => line.trim()), title: text, inner: { rows: [] }, read: () => [] };
}
export function cutLater(text: string): Row {
  const cut: Row = read();
  cut.ids = text.split(' ');
  return cut;
}
export function cutTwice(text: string): Row {
  let ids: string[] = [];
  ids = text.split(' ');
  return { ids, title: text, inner: { rows: [] }, read: () => [] };
}
export function cutElsewhere(text: string): Row {
  const lines = text.split(' ');
  const ids = names(lines.length);
  return { ids, title: text, inner: { rows: [] }, read: () => [] };
}
export function cutUnset(text: string): Row {
  let ids: string[];
  ids = text.split(' ');
  return { ids, title: text, inner: { rows: [] }, read: () => [] };
}
