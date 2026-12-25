import { find } from 'lodash';
export const f = (xs: X[], rows: Row[]) => xs.map((x) => find(rows, (r) => r.id === x.id));
