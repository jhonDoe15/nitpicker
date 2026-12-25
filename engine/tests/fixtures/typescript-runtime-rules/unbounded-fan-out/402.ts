for (const part of splitEvery(20, urls)) {
  await Promise.all(part.map((item) => fetch(item)));
}
