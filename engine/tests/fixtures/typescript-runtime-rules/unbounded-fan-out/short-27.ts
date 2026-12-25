for (const part of chunk(ids, ids.size)) {
  await Promise.all(part.map((id) => fetch(id)));
}
