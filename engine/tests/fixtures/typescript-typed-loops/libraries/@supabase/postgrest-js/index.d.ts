export interface PostgrestBuilder extends PromiseLike<{ data: any; error: any }> {
  select(columns?: string): PostgrestBuilder;
  upsert(rows: object | object[]): PostgrestBuilder;
  gt(column: string, value: unknown): PostgrestBuilder;
  limit(count: number): PostgrestBuilder;
  delete(): PostgrestBuilder;
  insert(rows: object | object[]): PostgrestBuilder;
  eq(column: string, value: unknown): PostgrestBuilder;
  in(column: string, values: readonly unknown[]): PostgrestBuilder;
}
