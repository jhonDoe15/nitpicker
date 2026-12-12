import { docs, posts, pages, cards, rows, notes, literal, liveDocs, aliveDocs, shownPages, visiblePages, Doc, Live } from './store';
export function f(d: Live<Doc>[]) { return d.map((x) => x.id); }