import { createEnv } from '@t3-oss/env-nextjs';
import { z } from 'zod';
export const env = createEnv({
  server: { DEBUG: z.coerce.boolean(), PORT: z.coerce.number() },
  client: { NEXT_PUBLIC_FLAG: z.coerce.boolean().default(false) },
  runtimeEnv: process.env,
});
