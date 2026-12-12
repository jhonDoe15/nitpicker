import { Repository } from 'typeorm';
import { User, Code } from './entities';
declare const repo: Repository<User>;
declare const codes: Repository<Code>;
declare const ids: number[];
declare const emails: string[];
declare const slugs: string[];
declare const events: { workspaceId: string; teamId: number; owner: { id: number } }[];
declare const workspaceId: string;
declare const skip: Set<number>;
declare const out: unknown[];
declare function use(value: unknown): void;
export async function run() {
  for (const teamId of ids) {
    const members = await repo.find({ where: { teamId }, order: { name: 'ASC' }, relations: ['team'] });
    out.push(members.map((member) => member.email));
  }
}
