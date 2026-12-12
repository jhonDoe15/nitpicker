import { useQuery } from '@tanstack/react-query';
function C({ slug }) { return useQuery({ queryKey: ["a", slug], queryFn: () => load(slug) }); }