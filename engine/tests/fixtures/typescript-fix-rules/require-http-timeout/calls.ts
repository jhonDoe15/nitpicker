import axios from 'axios';

export async function calls(url: string, options: RequestInit, parts: [string]) {
  await fetch(url);
  await fetch(url, { method: 'POST' });
  await fetch(url, {});
  await fetch(url, { /* none */ });
  await fetch(url, options);
  await fetch(...parts);
  await globalThis.fetch(url);
  await fetch(url, undefined, 1);
  await axios.get(url);
  await axios.get(url, { headers: {} });
  await axios.post(url, {});
  await axios.post(url, {}, { headers: {} });
  await axios(url);
  await axios['get'](url);
  const client = axios.create();
  return client;
}
