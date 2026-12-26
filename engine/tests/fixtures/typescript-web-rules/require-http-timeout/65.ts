import got from "got";
export const client = got.extend({ timeout: { connect: 1000 } });
