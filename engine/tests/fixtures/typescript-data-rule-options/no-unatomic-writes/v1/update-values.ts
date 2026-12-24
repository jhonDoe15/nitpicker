async function run(o) {
  await orderRepo.createQueryBuilder().update({ paid: true }).execute();
  await itemRepo.save(o);
}
