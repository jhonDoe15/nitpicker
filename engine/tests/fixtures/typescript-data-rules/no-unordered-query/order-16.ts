export async function list(prisma, page: number) {
  const paging: Paging = { skip: page * 20, take: 20 };
  return prisma.customer.findMany(paging);
}
