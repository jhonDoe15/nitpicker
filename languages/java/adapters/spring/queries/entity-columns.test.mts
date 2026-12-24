import { afterEach, describe, expect, it } from 'vitest';
import { project, removeProjects } from '../__tests__/spring-config-projects.mts';
import { entityColumns } from './entity-columns.mts';

afterEach(removeProjects);

describe('entityColumns', () => {
  it('knows no column of an entity whose body is not written yet', () => {
    const root = project({ 'src/main/java/shop/Marker.java': '@Entity\nclass Marker\n' });

    expect(entityColumns(root, ['src/main/java']).isColumnOf('Marker', 'getName')).toBe(false);
  });
});
