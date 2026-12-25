export async function removeExpired(prisma, page: number) {
  const expired = await prisma.version.findMany({ skip: page * 500, take: 500 });
  await prisma.version.deleteMany({ where: { id: { in: expired.map((version) => version.id) } } });
}
