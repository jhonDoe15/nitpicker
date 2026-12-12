import { second, helpers, Wrapper } from './shared/extra';
export const x = [second.call(null, 'a'), second.apply(null, ['a']), second.bind(null), ['a'].map(second), ['a'].map(helpers.find), new Array(Wrapper), helpers.find.call(helpers, 'a'), second?.('a'), (second)('a'), (0, second)('a'), second!('a'), (second as typeof second)('a')];
