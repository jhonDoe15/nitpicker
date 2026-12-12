import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export async function f(req: { params: { id: string } }) { const { id } = req.params; return prisma.booking.findFirst({ where: { id } }); }
