for (const part of urls.chunk(20)) {
  await Promise.all(part.map((item) => fetch(item)));
}
