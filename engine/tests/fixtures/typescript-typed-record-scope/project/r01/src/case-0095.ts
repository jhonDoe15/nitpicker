import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export function f(input: any) { assertCanRead(input); return ticketRepository.findOneBy({ id: input.id }); }
declare function assertCanRead(x: any): void;
