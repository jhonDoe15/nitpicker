export async function upload(urls: { map(run: unknown): Promise<void>[] }) {
  await Promise.all(urls.map((item) => fetch(item)));
}
