export async function f1(db, ids, row, n) {
  return db.all(`select 1 from a where id in (${ids.join(',')})`);
}
export async function f2(db, ids, row, n) {
  return db.all(`select 1 from a where id in (${ids.map((id) => id.x).join(',')})`);
}
export async function f3(db, ids, row, n) {
  return db.all(`select 1 from a where id = any(${ids.map(() => '?').join(',')})`);
}
export async function f4(db, ids, row, n) {
  return db.all(`select 1 from a where id in (${ids.map(() => '?')})`);
}
export async function f5(db, ids, row, n) {
  return db.all(`select 1 from a where id in (${ids.map(mark).join(',')})`);
}
export async function f6(db, ids, row, n) {
  return db.all(`select 1 from a where id in (0, ${ids.map(() => '?').join(',')})`);
}
export async function f7(db, ids, row, n) {
  return db.all('insert into a values (' + ids.map(() => '?').join(',') + ')');
}
export async function f8(db, ids, row, n) {
  const marks = ids.map(() => '?').join(',');
  return db.all(`insert into a values (${marks})`);
}
export async function f9(db, ids, row, n) {
  if (ids.length > 500) throw n;
  return db.all(`select 1 from a where id in (${ids.map(() => '?').join(',')})`);
}
export async function f10(db, ids, row, n) {
  const { length } = ids.map(() => '?').join(',');
  return length;
}
export async function f11(db, ids, row, n) {
  return db.all(`select ${n} from a where id in (` + ids.map(() => '?').join(',') + ')');
}
export async function f12(db, ids, row, n) {
  return db.all(`select 1 from a where id not in ( ${ids.map(() => '?').join(', ')} )`);
}
export async function f13(db, ids, row, n) {
  return db.all(`select 1 from a where id in (${ids.map(() => '?::uuid').join()})`);
}
export async function f14(db, ids, row, n) {
  return db.all('select 1 from a where id in (' + ids.map(() => '?').join(',') + ')');
}
export async function f15(db, ids, row, n) {
  return db.all(`select ${n} from a ` + `where id IN (` + ids.map(() => `?`).join(',') + `)`);
}
export async function f16(db, ids, row, n) {
  return db.all(n + ' where id in (' + ids.map((_, at) => '$' + (at + 1)).join(',') + ')');
}
export async function f17(db, ids, row, n) {
  const marks = ids
    .map((_, at) => {
      return `$${at + n}::uuid[]`;
    })
    .join(',');
  const where = `id in (${marks})`;
  return db.all(where);
}
export async function f18(db, ids, row, n) {
  return db.all(
    `select 1 from a where id in (${Object.keys(row)
      .map(() => '?')
      .join(',')})`,
  );
}
