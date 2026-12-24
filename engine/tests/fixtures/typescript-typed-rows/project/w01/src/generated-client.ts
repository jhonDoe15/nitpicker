import * as runtime from '@prisma/client/runtime/library';
import $Public = runtime.Types.Public;
export type PrismaPromise<T> = $Public.PrismaPromise<T>
type Row = { id: string };
export declare const prismaGenerated: {
  order: { findFirst(args?: { where?: object }): Promise<Row | null> };
};
