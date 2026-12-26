import { sendInTurn, sendLater } from "./turns";

export async function newsletter(addresses: string[]): Promise<void> {
  await Promise.all(addresses.map((address) => sendInTurn(address)));
  await Promise.all(addresses.map(sendLater));
}
