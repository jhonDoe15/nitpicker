for (const part of chunk(ids, this.settings.size)) {
  await Promise.all(part.map((id) => fetch(id)));
}
