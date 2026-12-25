export async function list(prisma, page: number) {
  const paging: Paging = { skip: page * 20, take: 20 };
  paging.orderBy = { id: 'asc' };
  return prisma.customer.findMany(paging);
}
