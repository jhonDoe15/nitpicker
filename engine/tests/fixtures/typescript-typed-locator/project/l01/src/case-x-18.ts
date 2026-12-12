import * as reg from './shared/registered';
export const x = [reg.namedFactory(), reg.arrowFactory(), new reg.Registered(), new reg.Registered().run(), reg.registry.build(), reg.registry.make(), reg.conditional(), reg.fallback(), reg.wrappedTwice(), reg.unregistered()];
