import { useQuery } from '@tanstack/react-query';
function C({ onDone }) { return useQuery({ queryKey: ["a"], queryFn: () => load().then(onDone) }); }