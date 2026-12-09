import { useQuery } from '@tanstack/react-query';
function C({ credentials }) { return useQuery({ queryKey: ["a"], queryFn: () => load(credentials) }); }