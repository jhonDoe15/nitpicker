async function run(o) {
  await orderRepo.createQueryBuilder().insert().values(o).execute();
  await orderRepo.save(o);
}
