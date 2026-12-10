export const early = 1;
function late(id: string) { return prisma.user.findUnique({ where: { id } }); }
export { late };