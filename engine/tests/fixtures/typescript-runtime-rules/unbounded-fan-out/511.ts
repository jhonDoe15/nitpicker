export async function run(prisma, input) {
  const total = await prisma.user.count();
  const users = await prisma.user.findMany({ take: input.sizes[0]() });
  await Promise.all(users.map((user) => fetch(user.url)));
}
