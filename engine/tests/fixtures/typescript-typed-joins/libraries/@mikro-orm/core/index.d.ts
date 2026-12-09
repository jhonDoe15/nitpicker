export declare class Collection<T> { getItems(): T[] }
export type Ref<T> = T & { unwrap(): T };
export declare enum LoadStrategy { JOINED = 'joined', SELECT_IN = 'select-in' }
export interface FindOptions {
  populate?: readonly string[];
  strategy?: LoadStrategy | 'joined' | 'select-in';
  fields?: string[];
  limit?: number;
  offset?: number;
  orderBy?: object;
  populateWhere?: object;
}
export declare class EntityManager {
  find<E>(entity: new () => E, where: object, options?: FindOptions): Promise<E[]>;
  findOne<E>(entity: new () => E, where: object, options?: FindOptions): Promise<E | null>;
}
export declare class EntityRepository<T> {
  findAll(options?: FindOptions): Promise<T[]>;
  find(where: object, options?: FindOptions): Promise<T[]>;
}
