export async function load(response: Response) { return JSON.parse(await response.text()); }
