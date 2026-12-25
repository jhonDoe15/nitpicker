export async function f1(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: id }, take: 1 } } }); }
export async function f2(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: id, role: n }, take: 1, select: { role: true } } } }); }
export async function f3(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: { equals: id } }, take: 1 } } }); }
export async function f4(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { badge: id }, take: 1 } } }); }
export async function f5(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { id }, take: 1 } } }); }
export async function f6(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: n ? { userId: id } : { badge: id }, take: 1 } } }); }
export async function f7(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { include: { tasks: { where: { day: n }, take: 1 } } } } }); }
export async function f8(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { drafts: { where: { title: n }, take: 1 } } }); }
export async function f9(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { drafts: { where: { key: n }, take: 1 } } }); }
export async function f10(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { owners: { where: { key: n }, take: 1 } } }); }
export async function f11(prisma, id, n) { return prisma.task.findUnique({ where: { id }, include: { member: { include: { tasks: { where: { day: n }, take: 1 } } } } }); }
export async function f12(prisma, id, n) { return prisma.unknown.findUnique({ where: { id }, include: { parts: { where: { id }, take: 1 } } }); }
export async function f13(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: n ? id : "none" }, take: 1 } } }); }
export async function f14(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: id ?? n }, take: 1 } } }); }
export async function f15(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { pages: { where: { id, version: n }, take: 1 } } }); }
export async function f16(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { pages: { where: { title: n }, take: 1 } } }); }
export async function f17(prisma, id, n) { return prisma[n].findUnique({ where: { id }, include: { members: { where: { userId: id }, take: 1 } } }); }
export async function f18(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { take: 1 } } }); }
export async function f19(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { role: n }, take: 1 } } }); }
export async function f20(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: { in: [id, n] } }, take: 1 } } }); }
export async function f21(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { OR: [{ userId: id }] }, take: 1 } } }); }
export async function f22(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: id }, take: 2 } } }); }
export async function f23(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: id }, take: 1, skip: 1 } } }); }
export async function f24(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: n ? { userId: id } : {}, take: 1 } } }); }
export async function f25(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { include: { tasks: { where: { slot: n }, take: 1 } } } } }); }
export async function f26(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { checks: { where: { title: n }, take: 1 } } }); }
export async function f27(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { notes: { where: { text: n }, take: 1 } } }); }
export async function f28(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { parts: { where: { userId: id }, take: 1 } } }); }
export async function f29(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { missing: { where: { userId: id }, take: 1 } } }); }
export async function f30(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { [n]: { where: { userId: id }, take: 1 } } }); }
export async function f31(prisma, id, n) { return prisma.unknown.findUnique({ where: { id }, include: { members: { where: { userId: id }, take: 1 } } }); }
export async function f32(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: n ? id : undefined }, take: 1 } } }); }
export async function f33(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: id ?? undefined }, take: 1 } } }); }
export async function f34(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: undefined }, take: 1 } } }); }
export async function f35(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { userId: { equals: null } }, take: 1 } } }); }
export async function f36(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { members: { where: { badge: null }, take: 1 } } }); }
export async function f37(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { pages: { where: { id }, take: 1 } } }); }
export async function f38(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { pages: { where: { slug: n }, take: 1 } } }); }
export async function f39(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { pages: { where: { code: n }, take: 1 } } }); }
export async function f40(prisma, id, n) { return prisma.folder.findUnique({ where: { id }, include: { marks: { where: { id }, take: 1 } } }); }
