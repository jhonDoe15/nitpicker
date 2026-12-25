import { memoize } from 'lodash';
export const slug = memoize((title: string) => title.toLowerCase());
