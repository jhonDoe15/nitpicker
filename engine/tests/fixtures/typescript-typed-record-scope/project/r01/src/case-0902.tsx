import { messageRepository, noteRepository, prisma, doesUserHaveAccess, checkPermission, load, Command, Repo, taskRepository, fileRepository, ticketRepository, UpdateTicketDto, Payload, Param, Body, Query, Cron, Controller, Internal } from './store';
export function F(props: { input: { id: string } }) { void prisma.booking.update({ where: { id: props.input.id } }); return <div>{"é😀"}</div>; }
