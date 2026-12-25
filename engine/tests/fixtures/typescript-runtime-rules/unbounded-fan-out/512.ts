export async function run(prisma, input) {
  const total = await prisma.user.count();
  const users = await prisma.user.findMany({ take: Math.min(await prisma.user.count(), 50) });
  await Promise.all(users.map((user) => fetch(user.url)));
}
