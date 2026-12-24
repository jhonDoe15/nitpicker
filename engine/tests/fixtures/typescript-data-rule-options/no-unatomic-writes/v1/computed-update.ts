async function run(o) {
  await orderRepo.createQueryBuilder().update(tables[key]).execute();
  await itemRepo.save(o);
}
