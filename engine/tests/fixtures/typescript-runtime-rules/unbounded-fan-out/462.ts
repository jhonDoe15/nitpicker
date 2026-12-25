for (const [rows] of pages) {
  await Promise.all(rows.map((item) => fetch(item)));
}
