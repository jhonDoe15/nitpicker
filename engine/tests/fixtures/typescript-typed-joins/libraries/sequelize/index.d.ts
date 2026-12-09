export declare class Model {
  static findAll<M extends Model>(this: new () => M, options?: object): Promise<M[]>;
  static findByPk<M extends Model>(this: new () => M, id: unknown, options?: object): Promise<M | null>;
  static findAndCountAll<M extends Model>(this: new () => M, options?: object): Promise<{ rows: M[]; count: number }>;
  static hasMany(target: unknown, options?: object): unknown;
  static belongsToMany(target: unknown, options?: object): unknown;
}
export type NonAttribute<T> = T & { readonly brand?: true };
