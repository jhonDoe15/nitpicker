import { ModuleRef } from '@nestjs/core';
export abstract class Base { constructor(protected readonly moduleRef: ModuleRef) {} }
export class Mailing extends Base { mailer() { const { moduleRef } = this; const { get } = moduleRef; return [this.moduleRef.get('a'), moduleRef.resolve('b'), get]; } }
