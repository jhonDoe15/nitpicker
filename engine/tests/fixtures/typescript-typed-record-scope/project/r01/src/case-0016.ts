import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export function f(input: { id: string }) { return prisma.booking.findFirst({ select: { id: true }, orderBy: { id: "asc" } }); }
