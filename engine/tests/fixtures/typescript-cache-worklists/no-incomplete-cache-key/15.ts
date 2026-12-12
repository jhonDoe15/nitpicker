import { useQuery } from '@tanstack/react-query';
function C({ accessToken }) { return useQuery({ queryKey: ["a"], queryFn: () => load(accessToken) }); }