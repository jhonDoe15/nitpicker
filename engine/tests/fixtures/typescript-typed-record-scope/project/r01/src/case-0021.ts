import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export async function f({ input }: { input: { bookingId: string } }) { return prisma.booking.findFirst({ where: { id: input.bookingId } }); }
