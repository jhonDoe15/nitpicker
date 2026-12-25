export async function run(prisma, input) {
  const total = await prisma.user.count();
  const users = await prisma.user.findMany({ take: input.limit ?? (await prisma.user.count()) });
  await Promise.all(users.map((user) => fetch(user.url)));
}
