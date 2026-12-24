import type { JsonObject } from '@prisma/client/runtime/library';
export type Label = { id: string; extra: JsonObject };
export declare const labels: {
  create(args: object): Promise<Label>;
  findUnique(args: object): Promise<Label | null>;
  findFirst(args: object): Promise<Label | null>;
};
