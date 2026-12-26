export async function expired(prisma, before: Date) {
  return prisma.version.findMany({ where: { createdAt: { lt: before } }, take: 500 });
}
