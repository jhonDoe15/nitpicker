export interface QueryBuilder extends Promise<any[]> {
  select(...columns: string[]): QueryBuilder;
  where(condition: object): QueryBuilder;
  whereIn(column: string, values: readonly unknown[]): QueryBuilder;
  orderBy(column: string): QueryBuilder;
  insert(rows: object | object[]): QueryBuilder;
  onConflict(column: string): QueryBuilder;
  ignore(): QueryBuilder;
  transacting(trx: Knex): QueryBuilder;
  del(): QueryBuilder;
}
export interface Knex {
  (table: string): QueryBuilder;
  transaction<T>(work: (trx: Knex) => Promise<T>): Promise<T>;
}
declare function knex(config: object): Knex;
export default knex;
