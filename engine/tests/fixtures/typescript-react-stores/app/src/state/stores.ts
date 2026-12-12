import { create } from 'zustand';
import { useSelector } from 'react-redux';

export const useCalendarStore = create<Calendar>()((set) => ({ startHour: 0, endHour: 24 }));
export const usePlainStore = create((set) => ({ items: [] }));
export const useAppSelector = useSelector.withTypes<RootState>();
export const useUntyped = useSelector.other<RootState>();
const useHidden = create((set) => ({ items: [] }));
export { useHidden as useRenamedStore };
export default create((set) => ({ items: [] }));
