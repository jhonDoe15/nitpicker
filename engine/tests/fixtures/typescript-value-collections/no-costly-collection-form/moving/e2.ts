import find from 'lodash/find';
export const f = (xs: X[]) => xs.map((x) => find(x.rows, ['id', x.id]));
