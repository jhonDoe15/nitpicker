import { and, eq, isNull } from 'drizzle-orm';
import { invites, teams } from './schema';

export const inviteSlot = (teamId: string, slot: number) =>
  and(eq(invites.teamId, teamId), eq(invites.slot, slot));
export function teamOf(team: typeof teams, slug: string) {
  return and(eq(team.slug, slug), isNull(team.name));
}
export const openInvites = (teamId: string) => eq(invites.teamId, teamId);
export const { hidden } = { hidden: (code: string) => eq(invites.code, code) };
export default (code: string) => eq(invites.code, code);
