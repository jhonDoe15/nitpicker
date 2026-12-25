import type { Type } from '@nestjs/common';
import { Library } from 'some-library';

declare const Plan: Type<object>;
const Made = class {};
function Old() {}

export class PlanStore {
  readonly #known = new Map<typeof Plan | typeof Made | typeof Old | typeof Library, number>();

  open(key: typeof Plan | typeof Made | typeof Old | typeof Library): void {
    this.#known.set(key, 1);
  }
}
