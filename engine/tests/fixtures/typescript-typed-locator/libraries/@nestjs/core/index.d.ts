import type { INestApplication } from '@nestjs/common';
export declare abstract class ModuleRef {
  abstract get<T>(token: unknown): T;
  abstract resolve<T>(token: unknown): Promise<T>;
  abstract create<T>(type: new () => T): Promise<T>;
}
export declare class NestFactory {
  static create(module: unknown): Promise<INestApplication>;
}
