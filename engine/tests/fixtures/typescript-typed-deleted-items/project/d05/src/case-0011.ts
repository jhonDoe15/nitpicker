import { docs, posts, pages, cards, rows, notes, literal, liveDocs, aliveDocs, shownPages, visiblePages, Doc, Live } from './store';
export const a = docs.find((d) => isAlive(d));
declare function isAlive(d: Doc): boolean;