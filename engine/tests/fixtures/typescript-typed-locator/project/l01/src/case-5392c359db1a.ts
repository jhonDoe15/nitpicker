import { ModuleRef } from '@nestjs/core';
export class Mailing { constructor(private readonly moduleRef: ModuleRef) {}
  mailer() { return this.moduleRef.get('mailer'); } }