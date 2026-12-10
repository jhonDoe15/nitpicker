export declare class ContainerInstance {
  get<T>(id: unknown): T;
  getMany<T>(id: unknown): T[];
}
export declare class Container {
  static get<T>(id: unknown): T;
  static getMany<T>(id: unknown): T[];
  static of(id?: string): ContainerInstance;
  static set(options: { id: unknown; factory: () => unknown }): void;
}
export declare function Service(options?: { factory: () => unknown }): ClassDecorator;
