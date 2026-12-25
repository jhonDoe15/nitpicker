import type { Layout as HeadLayout } from '../../../adapters/typed/head-policy.mts';
import type { Layout as SourceLayout } from '../../architecture/typed/boundary-types.mts';

export type ProjectLayout = HeadLayout & SourceLayout;
