import { and, eq, isNull } from 'drizzle-orm';
import * as schema from './schema';
import { invites, teams } from './schema';

export const inviteSlot = (teamId: string, slot: number) =>
  and(eq(invites.teamId, teamId), eq(invites.slot, slot));
export function teamOf(team: typeof teams, slug: string) {
  return and(eq(team.slug, slug), isNull(team.name));
}
export const openInvites = (teamId: string) => eq(invites.teamId, teamId);
export const { hidden } = { hidden: (code: string) => eq(invites.code, code) };
export const ofTeam = () => eq(invites.code, teams.slug);
export const bySchema = (code: string) => eq(schema.invites.code, code);
export default (code: string) => eq(invites.code, code);
