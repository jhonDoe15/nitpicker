import { useQuery } from '@tanstack/react-query';
function C({ load }) { return useQuery({ queryKey: ["a"], queryFn: () => load() }); }