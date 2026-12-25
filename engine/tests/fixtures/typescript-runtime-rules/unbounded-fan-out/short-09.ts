for (const part of chunk(ids, options.size)) {
  await Promise.all(part.map((id) => fetch(id)));
}
