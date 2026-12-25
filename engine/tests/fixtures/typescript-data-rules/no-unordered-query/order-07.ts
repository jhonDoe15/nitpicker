export async function removeExpired(prisma) {
  let removed: number;
  do {
    const expired = await prisma.version.findMany({ where: { state: 'expired' }, take: 500 });
    const ids = expired.map((version) => version.id);
    removed = ids.length;
    await prisma.version.deleteMany({ where: { id: { in: ids } } });
  } while (removed === 500);
}
