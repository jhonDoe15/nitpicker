interface RedisCommander {
  get(key: string): Promise<string | null>;
  mget(keys: string[]): Promise<(string | null)[]>;
  set(key: string, value: string, mode?: string, seconds?: number): Promise<'OK'>;
}
export interface ChainableCommander {
  get(key: string): this;
  exec(): Promise<unknown[]>;
}
export declare class Redis implements RedisCommander {
  get(key: string): Promise<string | null>;
  mget(keys: string[]): Promise<(string | null)[]>;
  set(key: string, value: string, mode?: string, seconds?: number): Promise<'OK'>;
  pipeline(): ChainableCommander;
  multi(): ChainableCommander;
}
export declare class Cluster implements RedisCommander {
  get(key: string): Promise<string | null>;
  mget(keys: string[]): Promise<(string | null)[]>;
  set(key: string, value: string, mode?: string, seconds?: number): Promise<'OK'>;
}
export default Redis;
