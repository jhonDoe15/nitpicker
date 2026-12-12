import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export function f(c: Command) { return messageRepository.findOne({ ...c, _id: c.notificationId }); }
