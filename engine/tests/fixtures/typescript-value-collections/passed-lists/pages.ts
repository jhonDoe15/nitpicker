export const PAGES = [{ id: 'a', tags: ['x'] }, { id: 'b', tags: ['y'] }];
const BASE = { one: [{ id: 'a' }], two: [{ id: 'b' }] };
export const NAMED = BASE.one;
export const { two: TWO } = BASE;
export const EACH = Object.values(BASE).map((pages) => pages);
export const GROWN = [{ id: 'a' }];
export const FILLED = { list: [{ id: 'a' }] };
FILLED.list.push({ id: 'b' });
GROWN.push({ id: 'a' });
export const LOADED = readPages();
export let SWAPPED = [{ id: 1 }];
export type Pair = { files: [File, File]; rest: [File, ...File[]]; all: File[] };
export interface Shape { files: readonly [File, File] }