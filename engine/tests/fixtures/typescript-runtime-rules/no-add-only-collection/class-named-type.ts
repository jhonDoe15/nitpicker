import type * as orm from 'typeorm';
import type { Type } from '@nestjs/common';

export class SessionService {
  private readonly known = new Map<orm.EntityTarget<object> | Type<object>, number>();

  open(key: orm.EntityTarget<object> | Type<object>): void {
    this.known.set(key, 1);
  }
}
