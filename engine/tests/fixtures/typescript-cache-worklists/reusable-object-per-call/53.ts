import { z } from 'zod';
function build() { z.object({ id: z.string() }).parse(seed); }
build();
