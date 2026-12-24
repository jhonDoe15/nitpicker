export interface PostgrestBuilder extends PromiseLike<{ data: any; error: any }> {
  select(columns?: string): PostgrestBuilder;
  delete(): PostgrestBuilder;
  insert(rows: object | object[]): PostgrestBuilder;
  eq(column: string, value: unknown): PostgrestBuilder;
  in(column: string, values: readonly unknown[]): PostgrestBuilder;
}
