declare const pool: { query(text: string): unknown };
declare class SelectQueryBuilder { where(text: string): unknown }
declare const selection: SelectQueryBuilder;
declare const users: { where(text: string): unknown };
declare const loose: any;
export const find = (id: string) => selection.where(`id = ${id}`);
