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
