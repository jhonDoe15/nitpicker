export interface QueryBuilder extends Promise<any[]> {
  select(...columns: string[]): QueryBuilder;
  where(condition: object): QueryBuilder;
  whereIn(column: string, values: readonly unknown[]): QueryBuilder;
  insert(rows: unknown): QueryBuilder;
  update(values: object): QueryBuilder;
  del(): QueryBuilder;
}
export interface Knex {
  (table: string): QueryBuilder;
}
declare function knex(config: object): Knex;
export default knex;
