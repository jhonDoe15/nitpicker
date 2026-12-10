type Factory<T> = (context: { container: Container }) => T;
export interface Binding<T> {
  toDynamicValue(factory: Factory<T>): Binding<T>;
  toFactory(factory: Factory<() => T>): Binding<T>;
  toProvider(factory: Factory<() => Promise<T>>): Binding<T>;
  onActivation(handler: (context: { container: Container }, value: T) => T): Binding<T>;
}
export declare class Container {
  bind<T>(id: unknown): Binding<T>;
  get<T>(id: unknown): T;
  getAsync<T>(id: unknown): Promise<T>;
  getAll<T>(id: unknown): T[];
  getNamed<T>(id: unknown, name: string): T;
  getTagged<T>(id: unknown, key: string, value: string): T;
  resolve<T>(target: new (...args: never[]) => T): T;
  load(...modules: unknown[]): void;
}
