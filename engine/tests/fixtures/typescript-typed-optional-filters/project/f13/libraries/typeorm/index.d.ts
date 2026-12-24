export declare class FindOperator<T> { constructor(value: T); readonly value: T; }
export type FindOptionsWhere<T> = { [P in keyof T]?: T[P] | FindOperator<T[P]> };
export type FindManyOptions<T> = {
  where?: FindOptionsWhere<T> | FindOptionsWhere<T>[];
  select?: (keyof T & string)[] | { [P in keyof T]?: boolean };
  relations?: string[] | Record<string, boolean>;
  order?: { [P in keyof T]?: "ASC" | "DESC" };
  withDeleted?: boolean;
  loadEagerRelations?: boolean;
  take?: number;
  skip?: number;
  lock?: { mode: string };
  cache?: boolean;
};
type Criteria<T> = string | number | FindOptionsWhere<T>;
export declare class DeleteResult { affected?: number }
export declare class UpdateResult { affected?: number }
export declare class InsertResult { identifiers: object[] }
export declare class Repository<T extends object> {
  find(options?: FindManyOptions<T>): Promise<T[]>;
  findBy(where: FindOptionsWhere<T> | FindOptionsWhere<T>[]): Promise<T[]>;
  findOne(options: FindManyOptions<T>): Promise<T | null>;
  findAndCount(options: FindManyOptions<T>): Promise<[T[], number]>;
  findAndCountBy(where: FindOptionsWhere<T>): Promise<[T[], number]>;
  findOneBy(where: FindOptionsWhere<T> | FindOptionsWhere<T>[]): Promise<T | null>;
  findOneOrFail(options: FindManyOptions<T>): Promise<T>;
  delete(criteria: Criteria<T>): Promise<DeleteResult>;
  update(criteria: Criteria<T>, data: Partial<T>): Promise<UpdateResult>;
  insert(entity: Partial<T> | Partial<T>[]): Promise<InsertResult>;
  save<E extends Partial<T>>(entity: E): Promise<E>;
  remove(entity: T): Promise<T>;
  create(entity?: Partial<T>): T;
}
export declare class EntityManager {
  find<T extends object>(target: new () => T, options?: FindManyOptions<T>): Promise<T[]>;
}
export declare function In<T>(values: readonly T[]): FindOperator<T>;
export declare function Not<T>(value: T): FindOperator<T>;
export declare function Entity(name?: string): ClassDecorator;
export declare function Unique(...columns: unknown[]): ClassDecorator;
export declare function VersionColumn(): PropertyDecorator;
export declare function UpdateDateColumn(): PropertyDecorator;
export declare function BeforeUpdate(): MethodDecorator;
export declare function AfterRemove(): MethodDecorator;
export declare function AfterLoad(): MethodDecorator;
export declare function PrimaryGeneratedColumn(strategy?: string | object, options?: object): PropertyDecorator;
export declare function PrimaryColumn(typeOrOptions?: string | object, options?: object): PropertyDecorator;
export declare function Column(typeOrOptions?: string | object, options?: object): PropertyDecorator;
export declare function ManyToOne(type: () => Function): PropertyDecorator;
export declare function OneToMany(type: () => Function, inverse: (value: any) => unknown): PropertyDecorator;
