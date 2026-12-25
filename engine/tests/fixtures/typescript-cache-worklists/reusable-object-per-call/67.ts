import { z } from 'zod';
import type { Request, Response } from 'express';
const read = (body: unknown) => z.object({ id: z.string() }).parse(body);
const load = (body: unknown) => read(body);
export function page(request: Request, response: Response) { response.send(load(request.body)); }
