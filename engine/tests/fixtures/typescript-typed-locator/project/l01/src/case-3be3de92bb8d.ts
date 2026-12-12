import { ModuleRef } from '@nestjs/core';
export class Mailing { constructor(private readonly moduleRef: ModuleRef) {}
  mailer() { return this.moduleRef.resolve('mailer'); }
  fresh() { return this.moduleRef.create(Mailing); } }