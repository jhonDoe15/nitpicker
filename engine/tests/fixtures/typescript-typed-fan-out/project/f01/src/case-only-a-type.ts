import type { Mailer } from "./types";

export async function newsletter(mailer: Mailer, addresses: string[]): Promise<void> {
  await Promise.all(addresses.map((address) => mailer.send(address)));
}
