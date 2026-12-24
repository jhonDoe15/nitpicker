"use server";
export async function load(url) {
  return fetch(url);
}
