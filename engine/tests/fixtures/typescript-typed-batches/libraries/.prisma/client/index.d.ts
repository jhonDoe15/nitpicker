export interface UserDelegate {
  findUnique(args: object): Promise<{ id: number; email: string; name: string; teamId: number } | null>;
  findFirst(args?: object): Promise<{ id: number; email: string; name: string; teamId: number } | null>;
  findUniqueOrThrow(args: object): Promise<{ id: number; email: string; name: string; teamId: number }>;
  findMany(args?: object): Promise<{ id: number; email: string; name: string; teamId: number }[]>;
  create(args: object): Promise<{ id: number; email: string; name: string; teamId: number }>;
  createMany(args: object): Promise<{ count: number }>;
  delete(args: object): Promise<{ id: number; email: string; name: string; teamId: number }>;
  deleteMany(args?: object): Promise<{ count: number }>;
  update(args: object): Promise<{ id: number; email: string; name: string; teamId: number }>;
  updateMany(args: object): Promise<{ count: number }>;
}
export interface TeamDelegate {
  findUnique(args: object): Promise<{ id: string; name: string } | null>;
  findFirst(args?: object): Promise<{ id: string; name: string } | null>;
  findUniqueOrThrow(args: object): Promise<{ id: string; name: string }>;
  findMany(args?: object): Promise<{ id: string; name: string }[]>;
  create(args: object): Promise<{ id: string; name: string }>;
  createMany(args: object): Promise<{ count: number }>;
  delete(args: object): Promise<{ id: string; name: string }>;
  deleteMany(args?: object): Promise<{ count: number }>;
  update(args: object): Promise<{ id: string; name: string }>;
  updateMany(args: object): Promise<{ count: number }>;
}
export interface DocDelegate {
  findUnique(args: object): Promise<{ id: string; title: string } | null>;
  findFirst(args?: object): Promise<{ id: string; title: string } | null>;
  findUniqueOrThrow(args: object): Promise<{ id: string; title: string }>;
  findMany(args?: object): Promise<{ id: string; title: string }[]>;
  create(args: object): Promise<{ id: string; title: string }>;
  createMany(args: object): Promise<{ count: number }>;
  delete(args: object): Promise<{ id: string; title: string }>;
  deleteMany(args?: object): Promise<{ count: number }>;
  update(args: object): Promise<{ id: string; title: string }>;
  updateMany(args: object): Promise<{ count: number }>;
}
export interface TagDelegate {
  findUnique(args: object): Promise<{ id: number; name: string; userId: number } | null>;
  findFirst(args?: object): Promise<{ id: number; name: string; userId: number } | null>;
  findUniqueOrThrow(args: object): Promise<{ id: number; name: string; userId: number }>;
  findMany(args?: object): Promise<{ id: number; name: string; userId: number }[]>;
  create(args: object): Promise<{ id: number; name: string; userId: number }>;
  createMany(args: object): Promise<{ count: number }>;
  delete(args: object): Promise<{ id: number; name: string; userId: number }>;
  deleteMany(args?: object): Promise<{ count: number }>;
  update(args: object): Promise<{ id: number; name: string; userId: number }>;
  updateMany(args: object): Promise<{ count: number }>;
}
export declare class PrismaClient {
  user: UserDelegate;
  team: TeamDelegate;
  doc: DocDelegate;
  tag: TagDelegate;
  $transaction<T>(work: (tx: Omit<PrismaClient, '$transaction'>) => Promise<T>): Promise<T>;
}
