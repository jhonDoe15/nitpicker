import { z } from 'zod';
import type { Request, Response } from 'express';
export function page(request: Request, response: Response) { response.send(z.object({ id: z.string() }).parse(request.body)); }
