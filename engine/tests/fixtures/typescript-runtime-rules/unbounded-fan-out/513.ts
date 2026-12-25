export async function run(urls) {
  let running = [];
  for (const url of urls) {
    running.push(fetch(url + 0));
    running.push(fetch(url + 1));
    running.push(fetch(url + 2));
    if (running.length > 9) { await Promise.all(running); running = []; }
  }
  await Promise.all(running);
}
