const groups = groupByCustomer(urls);
for (const group of groups) {
  await Promise.all(group.map((item) => fetch(item)));
}
