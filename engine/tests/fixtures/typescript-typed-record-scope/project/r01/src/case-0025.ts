import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export function f(dto: UpdateTicketDto, t: string) { return ticketRepository.findOne({ tenantId: t, ticketId: dto.ticketId }); }
