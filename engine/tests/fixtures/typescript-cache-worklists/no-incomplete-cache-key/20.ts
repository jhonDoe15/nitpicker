import { useQuery } from '@tanstack/react-query';
function C() { const { env } = useEnv(); return useQuery({ queryKey: ["a", slug], queryFn: () => load({ environmentId: env?._id, slug }) }); }