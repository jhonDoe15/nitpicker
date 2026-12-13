package kf;

import java.util.Map;
import java.util.Optional;

class B<T> {
	private Object[] elements = new Object[4];

	private static final Map<Class<?>, Object> MAPPING = Map.ofEntries(
		Map.entry(Boolean.class, Boolean.FALSE),
		Map.entry(Integer.class, 0));

	static Optional<Boolean> opt() {
		return Optional.of(Boolean.TRUE);
	}

	static void take(Boolean b) {
	}

	static void use() {
		take(Boolean.TRUE);
	}

	@SuppressWarnings("unchecked")
	final T baseGet(Object key) {
		Object value = elements[0];
		if (value instanceof Object[]) {
			T[] array = (T[]) value;
			for (T object : array) {
				if (object.equals(key)) {
					return object;
				}
			}
		}
		if (value instanceof Object[]) {
			Object[] array = (Object[]) value;
			return (T) array[0];
		}
		return null;
	}
}
