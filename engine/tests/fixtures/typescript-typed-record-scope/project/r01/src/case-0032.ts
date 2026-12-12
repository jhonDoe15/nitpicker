import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export class C { find(@Parameters() q: any) { return ticketRepository.findOne({ id: q.id }); } }
declare function Parameters(): ParameterDecorator;
