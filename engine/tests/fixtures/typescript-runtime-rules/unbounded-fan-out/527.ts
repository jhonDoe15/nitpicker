export async function run(prisma, input) {
  const total = await prisma.user.count();
  const users = await prisma.user.findMany({ take: await prisma.user.countDocuments() });
  await Promise.all(users.map((user) => fetch(user.url)));
}
