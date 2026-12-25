import type { Request } from "express";
export const load = (request: Request, url) => fetch(url);
