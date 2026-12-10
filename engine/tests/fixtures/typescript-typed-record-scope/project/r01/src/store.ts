export declare class Repo {
  findOne(filter: object): Promise<any>;
  find(filter: object): Promise<any>;
  findOneBy(filter: object): Promise<any>;
  update(filter: object, data?: object): Promise<any>;
  updateMany(filter: object, data?: object): Promise<any>;
  delete(filter: object): Promise<any>;
  deleteOne(filter: object): Promise<any>;
  findOneAndUpdate(filter: object, data?: object): Promise<any>;
}
export declare const messageRepository: Repo;
export declare const noteRepository: Repo;
export declare const taskRepository: Repo;
export declare const fileRepository: Repo;
export declare const ticketRepository: Repo;
export declare const prisma: { booking: Repo & { findFirst(args: object): Promise<any>; findUnique(args: object): Promise<any> }; team: Repo & { findFirst(args: object): Promise<any> } };
export declare function doesUserHaveAccess(userId: string, id: string): Promise<boolean>;
export declare function checkPermission(id: string): void;
export declare function load(id: string): Promise<any>;
export interface Command { notificationId: string; environmentId: string; subscriberId: string }
export interface UpdateTicketDto { id: string; ticketId: string }
export interface Payload<T> { data: T; id: string }
export declare function Param(name?: string): ParameterDecorator;
export declare function Body(): ParameterDecorator;
export declare function Query(): ParameterDecorator;
export declare function Cron(spec: string): MethodDecorator;
export declare function Controller(path: string): ClassDecorator;
export declare function Internal(): ClassDecorator;
