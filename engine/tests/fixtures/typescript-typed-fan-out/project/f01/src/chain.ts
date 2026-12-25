import { sendMail } from "./send-mail";

export async function second(address: string): Promise<void> {
  await sendMail(address);
}

export async function third(address: string): Promise<void> {
  await second(address);
}

export async function fourth(address: string): Promise<void> {
  await third(address);
}
