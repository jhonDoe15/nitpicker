for (const [host, rows] of groups) {
  await Promise.all(rows.map((item) => fetch(item)));
}
