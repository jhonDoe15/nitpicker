export declare class Container { get(id: string): string; }
export declare function bind(id: string): { toDynamicValue(factory: () => unknown): void };
