await assetRepo.createQueryBuilder('a').getMany();
await source.createQueryBuilder().from('assets', 'a').getMany();
await assetRepo.createQueryBuilder('a').from(tables[asset], 'a').getMany();
await db.select().from(tables[asset]);
await db.select().from(assets);
await orderRepo.createQueryBuilder('o').getMany();
