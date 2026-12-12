import { useQuery } from '@tanstack/react-query';
function C() { const { id } = useParams(); return useQuery({ queryKey: ["a"], queryFn: () => load(id) }); }