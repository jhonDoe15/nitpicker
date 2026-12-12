export interface FindOneOptions<T> {
  where?: unknown;
  relations?: unknown;
  relationLoadStrategy?: 'join' | 'query';
  order?: unknown;
  take?: number;
  skip?: number;
  withDeleted?: boolean;
  select?: unknown;
  lock?: unknown;
  loadRelationIds?: unknown;
}
export declare class SelectQueryBuilder<T> {
  leftJoinAndSelect(property: string | Function, alias: string, condition?: string): this;
  innerJoinAndSelect(property: string | Function, alias: string, condition?: string): this;
  where(condition: string, parameters?: object): this;
  select(selection?: string): SelectQueryBuilder<T>;
  from<E>(entity: new () => E, alias: string): SelectQueryBuilder<E>;
  getMany(): Promise<T[]>;
}
export declare class Repository<T> {
  find(options?: FindOneOptions<T>): Promise<T[]>;
  findOne(options: FindOneOptions<T>): Promise<T | null>;
  findAndCount(options?: FindOneOptions<T>): Promise<[T[], number]>;
  createQueryBuilder(alias?: string): SelectQueryBuilder<T>;
}
export declare class EntityManager {
  find<E>(entity: new () => E, options?: FindOneOptions<E>): Promise<E[]>;
  createQueryBuilder<E>(entity: new () => E, alias: string): SelectQueryBuilder<E>;
  createQueryBuilder(): SelectQueryBuilder<unknown>;
}
export declare function Entity(): ClassDecorator;
export declare function OneToMany(...args: unknown[]): PropertyDecorator;
export declare function ManyToMany(...args: unknown[]): PropertyDecorator;
export declare function ManyToOne(...args: unknown[]): PropertyDecorator;
