export async function GET() {
  return fetch("https://shop.test/orders", { next: { revalidate: 60 } });
}
