import { type Request } from "express";
export const load = (from: Request, url) => fetch(url);
