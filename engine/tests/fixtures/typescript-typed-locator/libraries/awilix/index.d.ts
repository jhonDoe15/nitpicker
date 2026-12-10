export interface AwilixContainer<Cradle extends object = {}> {
  readonly cradle: Cradle;
  resolve<T>(name: string): T;
  createScope(): AwilixContainer<Cradle>;
}
export declare function createContainer(): AwilixContainer<any>;
export declare function asFunction<T>(fn: (...args: any[]) => T): { singleton(): unknown };
export declare function asClass<T>(type: new (...args: any[]) => T): { singleton(): unknown };
export declare function asValue<T>(value: T): unknown;
