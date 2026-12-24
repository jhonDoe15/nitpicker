async function f(db) {
  await db.selectFrom('album').selectAll().execute();
  return db.selectFrom('asset').selectAll().execute();
}
