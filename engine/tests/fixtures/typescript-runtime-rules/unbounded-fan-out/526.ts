export async function run(prisma, input) {
  const total = await prisma.user.count();
  const users = await prisma.user.findMany({ take: total });
  await Promise.all(users.map((user) => fetch(user.url)));
}
