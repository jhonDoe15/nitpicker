export async function format(address: string): Promise<string> {
  return address.trim().toLowerCase();
}
