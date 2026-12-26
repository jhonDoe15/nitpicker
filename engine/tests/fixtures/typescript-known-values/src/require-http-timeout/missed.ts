import https from "node:https";
import type { RequestOptions } from "node:https";
export const get = (url: string, receive: (res: unknown) => void) => https.get(url, receive);
