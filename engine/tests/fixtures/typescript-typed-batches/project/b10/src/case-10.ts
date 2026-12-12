import { PrismaClient } from '@prisma/client';
declare const prisma: PrismaClient;
declare const ids: number[];
declare const emails: string[];
declare const teamIds: string[];
declare const events: { ownerId: number; teamId: string }[];
declare const scope: number;
declare const out: unknown[];
declare function use(value: unknown): void;
export class Service {
  constructor(private readonly prisma: PrismaClient) {}
  async run() {
    for (const id of ids) {
      const user = await this.prisma.user.findUnique({ where: { id: id } });
      console.log(user);
    }
  }
}
