declare namespace runtime { interface PrismaPromise<T> extends Promise<T> {} }
export interface OrderDelegate {
  create(args: { data: object }): runtime.PrismaPromise<{ id: string }>;
}
