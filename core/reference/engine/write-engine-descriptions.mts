import { readDescriptionSources, writeEngineDescriptions } from './engine-descriptions.mts';

writeEngineDescriptions(readDescriptionSources());
