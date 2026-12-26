import { useEffect, useState } from 'react';
import { useActions, useAliased, useRows, useStableFilters } from '@hooks/index';
import useDefaultRows from '../hooks/use-rows';
import { useQueryObject } from '../hooks/use-filters';
import { useLibrary } from 'some-library';

export function Panel() {
  const [found, setFound] = useState<unknown>();
  const filters = useAliased();
  const stable = useStableFilters();
  const query = useQueryObject();
  const rows = useRows();
  const others = useDefaultRows();
  const library = useLibrary();
  const { reset, add, count } = useActions();

  useEffect(() => {
    fetch('/api').then(setFound);
  }, [filters, stable, query, rows]);

  useEffect(() => {
    setFound(add);
  }, [add, reset, count, others, library]);

  useEffect(() => {
    document.title = String(filters);
  }, [filters]);

  return <div>{String(found)}</div>;
}
