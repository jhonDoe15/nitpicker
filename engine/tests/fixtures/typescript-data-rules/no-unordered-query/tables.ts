import { index, integer, pgTable, text, uniqueIndex } from 'drizzle-orm/pg-core';
import { eq } from 'drizzle-orm';

const ACTIVE = 'active';
export const invites = pgTable(
  'invites',
  {
    code: text('code').notNull().unique(),
    teamId: text('team_id'),
    slot: integer('slot'),
    email: text('email'),
    status: text('status'),
  },
  (table) => [
    uniqueIndex('invites_team_slot').on(table.teamId, table.slot),
    uniqueIndex('invites_active').on(table.email).where(eq(table.status, ACTIVE)),
    index('invites_email').on(table.email),
  ],
);
const seats = pgTable('seats', { place: text('place').primaryKey(), room: text('room') });
export { seats as places };
export default pgTable('teams', { slug: text('slug').unique(), name: text('name') });
