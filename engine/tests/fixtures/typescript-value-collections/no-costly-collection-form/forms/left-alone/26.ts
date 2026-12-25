export function podium(ranks: Rank[]) {
  const podium = [];
  for (let place = 1; place <= 3; place += 1) {
    podium.push(ranks.find((rank) => rank.place === place));
  }
  return podium;
}