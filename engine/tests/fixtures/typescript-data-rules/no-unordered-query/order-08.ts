export async function list(prisma, page: number) {
  const paging = { skip: page * 20, take: 20, orderBy: { id: 'asc' } };
  return prisma.customer.findMany(paging);
}
