import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export class K { #messages: Repo = messageRepository; find(c: Command) { return this.#messages.findOne({ _id: c.notificationId }); } }
