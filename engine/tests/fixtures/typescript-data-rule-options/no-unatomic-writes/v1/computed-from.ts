async function run(o) {
  await orderRepo.createQueryBuilder().delete().from(tables[key]).execute();
  await itemRepo.save(o);
}
