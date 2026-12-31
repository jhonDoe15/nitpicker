import { OBJECT_LISTING_RULE } from '../../../catalog/rules/review-rule-names.mts';
import type { MinedRule } from '../review-types.mts';

export const OBJECT_LISTING_EXCEPTION_RULE = `pmd/${OBJECT_LISTING_RULE}`;

const LISTING_MESSAGE =
  'An object-store listing call returns one page (1000 keys) and the rest is ignored. Use the ' +
  'paginator (`listObjectsV2Paginator(request)`), or loop on `isTruncated()` and `nextContinuationToken()`. ' +
  'An existence check sets `maxKeys(1)`.';
const SEARCH_MESSAGE =
  'RediSearch `FT.SEARCH` returns 10 documents by default, so ' +
  'the rest is ignored. Set `Query.limit(offset, count)` ' +
  'and loop on the offset until a page comes back short.';

export const unpagedListingRule: MinedRule = {
  id: OBJECT_LISTING_RULE,
  message: (data) => (data['kind'] === 'search' ? SEARCH_MESSAGE : LISTING_MESSAGE),
};

export const OBJECT_LISTING_ALLOWED = LISTING_MESSAGE;
