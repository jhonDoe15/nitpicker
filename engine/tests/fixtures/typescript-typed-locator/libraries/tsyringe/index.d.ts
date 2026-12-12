export interface DependencyContainer {
  register<T>(token: unknown, provider: { useFactory: (container: DependencyContainer) => T }): DependencyContainer;
  resolve<T>(token: unknown): T;
  resolveAll<T>(token: unknown): T[];
  createChildContainer(): DependencyContainer;
}
export declare const container: DependencyContainer;
export declare function instanceCachingFactory<T>(factory: (c: DependencyContainer) => T): (c: DependencyContainer) => T;
export declare function predicateAwareClassFactory<T>(predicate: (c: DependencyContainer) => boolean, a: new () => T, b: new () => T): (c: DependencyContainer) => T;
