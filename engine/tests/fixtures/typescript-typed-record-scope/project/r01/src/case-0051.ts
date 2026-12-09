import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export function f(request: any, me: any) { const t = taskRepository.find({ id: request.id }); return me.org_id === request.org_id ? t : null; }
