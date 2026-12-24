declare let repo: any;
declare let ids: any;
declare let use: any;
declare let size: any;
declare let api: any;
declare let total: any;
declare let done: any;
declare let i: any;

export async function case1(this: any) {
  for (let page = 1; ; page++) { const rows = await repo.find({ skip: (page - 1) * size, take: size }); if (rows.length < size) break; }
}

export async function case2(this: any) {
  for (let page = 0; ; page = page + 1) { const skip = page * size; const rows = await repo.find({ skip, take: size }); if (rows.length < size) { return; } }
}

export async function case3(this: any) {
  for (let page = 0; ; page++) { const rows = await repo.createQueryBuilder("u").offset(page * 500).limit(500).getMany(); if (!rows.length) break; }
}

export async function case4(this: any) {
  let page = 0; let rows; do { rows = await repo.find({ skip: page * 500, take: 500 }); page++; } while (rows.length === 500);
}

export async function case5(this: any) {
  for (let page = 0; ; page++) { const { items } = await repo.find({ skip: page * 500, take: 500 }); if (items.length === 0) break; }
}

export async function case6(this: any) {
  for (let page = 0; ; page++) { const result = await api.list({ offset: page * 100 }); if (result.data.items.length > 0) { use(result); } else { break; } }
}

export async function case7(this: any) {
  for (let page = 0; ; page++) { const rows = await repo.find({ skip: page * 500, take: 500 }); const count = rows.length; if (count < 500) break; }
}

export async function case8(this: any) {
  for (let page = 0; ; page++) { const rows = await repo.find({ skip: page * 500, take: 500 }); if (!rows.length) break; await repo.remove(rows); }
}

export async function case9(this: any) {
  for (let offset = 0; offset < total; offset += 500) { await repo.createQueryBuilder("u").offset(offset).limit(500).getMany(); }
}

export async function case10(this: any) {
  for (let i = 0; ; i++) { const rows = await repo.find({ skip: i, take: 1 }); if (!rows.length) break; }
}

export async function case11(this: any) {
  for (let i = 0; ; i++) { const row = await repo.findOne({ skip: i * 1 }); if (!row) break; }
}

export async function case12(this: any) {
  for (let i = 0; i < ids.length; i++) { const rows = await repo.find({ where: { userId: ids[i] }, skip: 0, take: 500 }); use(rows.length); }
}

export async function case13(this: any) {
  for (let page = 0; ; page++) { const rows = await repo.find({ skip: page * 500, take: 500 }); use(rows); if (done()) break; }
}

export async function case14(this: any) {
  for (let page = 0; ; page++) { const rows = await repo.find({ skip: page * 500, take: 500 }); if (rows.length) { for (const row of rows) { if (row.last) break; } } }
}

export async function case15(this: any) {
  for (let page = 9; ; page--) { const rows = await repo.find({ skip: page * 500, take: 500 }); if (!rows.length) break; }
}
