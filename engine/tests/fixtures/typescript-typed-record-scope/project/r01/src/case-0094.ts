import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export function f(input: any) { return ticketRepository.findOneBy({ id: input.id, notes: [1].filter(() => isAllowed()) }); }
declare function isAllowed(): boolean;
