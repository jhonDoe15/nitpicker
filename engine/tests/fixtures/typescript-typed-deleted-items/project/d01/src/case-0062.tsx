import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const A = () => <ul>{items.map((item) => <li>{item.label}{"é😀"}</li>)}</ul>;