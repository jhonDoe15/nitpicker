import { NAMES, namesOf } from './values';

const more = { spread: ['a'] };
export const known = { ids: NAMES, 'quoted ids': ['a'], text: 'a', read: namesOf([]), held: NAMES } as const;
export const checked = { ids: ['a'] } satisfies Record<string, string[]>;
export const spread = { ids: ['a'], ...more };
export const doubled = { [more.spread[0]]: 'a', ids: ['a'] };
export const twice = { ids: ['a'], ids: 'a' };
export const getter = { get ids() { return 'a'; } };
export const typed: { ids: string } = { ids: 'a' };
export let changing = { ids: ['a'] };
export default { ids: ['a'] };
