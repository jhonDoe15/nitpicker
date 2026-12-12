import { ModuleRef } from '@nestjs/core';
export class Mailing { constructor(private readonly moduleRef: ModuleRef) {}
  mailer: unknown;
  onModuleInit() { this.mailer = this.moduleRef.get('mailer'); } }