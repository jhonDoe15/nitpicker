export interface INestApplicationContext {
  get<T>(token: unknown): T;
  resolve<T>(token: unknown): Promise<T>;
}
export interface INestApplication extends INestApplicationContext {
  listen(port: number): Promise<void>;
}
