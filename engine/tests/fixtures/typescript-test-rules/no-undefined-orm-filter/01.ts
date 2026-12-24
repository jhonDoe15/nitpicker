import { afterAll, beforeAll } from 'vitest';
import { prisma } from './db';

let workspaceId: string;
let user: { id: string } | undefined;

beforeAll(async () => {
  workspaceId = (await prisma.workspace.create({ data: {} })).id;
  user = await prisma.user.create({ data: {} });
});

afterAll(async () => {
  await prisma.audit.deleteMany({ where: { workspaceId } });
  await prisma.workspace.deleteMany({ where: { id: workspaceId } });
  await prisma.member.updateMany({ where: { workspace: { ownerId: workspaceId } }, data: { active: false } });
  await prisma.session.deleteMany({ where: { userId: user?.id } });
});
