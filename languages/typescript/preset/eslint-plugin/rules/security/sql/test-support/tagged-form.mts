const EXAMPLE = `SELECT * FROM users WHERE id = \${id}`;
const TAGGED_TEMPLATES = new Map([
  ['@prisma/client', `\`prisma.$queryRaw\`${EXAMPLE}\`\` (Prisma)`],
  ['drizzle-orm', `\`sql\`${EXAMPLE}\`\` from drizzle-orm`],
  ['kysely', `\`sql\`${EXAMPLE}\`\` from kysely`],
  ['postgres', `\`sql\`${EXAMPLE}\`\` (postgres)`],
  ['slonik', `\`sql.unsafe\`${EXAMPLE}\`\` from slonik`],
  ['@databases/pg', `\`sql\`${EXAMPLE}\`\` from @databases/pg`],
  ['sql-template-strings', `\`SQL\`${EXAMPLE}\`\` from sql-template-strings`],
]);

const ANY_TAGGED_TEMPLATE = `a tagged template where the driver has one (\`sql\`... \${id}\`\` in drizzle-orm, kysely or postgres, \`prisma.$queryRaw\`...\`\`), or `;

/** How the message of `no-sql-string-building` names the tagged template of a library. */
export function taggedForm(library?: string): string {
  const form = library === undefined ? undefined : TAGGED_TEMPLATES.get(library);
  return form === undefined ? ANY_TAGGED_TEMPLATE : `${form}, or `;
}
