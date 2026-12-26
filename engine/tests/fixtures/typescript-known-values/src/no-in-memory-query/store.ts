import { Repository } from 'typeorm';
export class Order { status = ""; first = ""; last = ""; get fullName() { return this.first + this.last; } }
export declare class Wrapper {
  find(workspaceId: string, options?: { where?: object }): Promise<Order[]>;
  findBy(where: object): Promise<Order[]>;
}
export declare class Overriding extends Repository<Order> {
  find(): Promise<Order[]>;
}
