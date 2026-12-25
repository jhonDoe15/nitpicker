export default async function handler(_request, response) {
  const answer = await fetch("https://shop.test/orders");
  response.status(answer.status).end();
}
