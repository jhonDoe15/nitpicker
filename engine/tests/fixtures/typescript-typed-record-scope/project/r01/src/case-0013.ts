import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export class AdminController { find(c: Command) { return messageRepository.findOne({ _id: c.notificationId }); } }
