import { useQuery } from '@tanstack/react-query';
function C() { const { env } = useEnv(); return useQuery({ queryKey: ["a", env?._id], queryFn: () => load(env?._id) }); }