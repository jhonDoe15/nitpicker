package kf;

import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.function.Supplier;

class C {
	static <T> T same(T t) {
		return t;
	}

	static void sink(Object o) {
	}

	static <T> void hold(T t) {
	}

	void run() {
		Map.Entry<Class<?>, Object> e = Map.entry(Boolean.class, Boolean.FALSE);
		List<Object> l = List.of(Boolean.TRUE);
		Map.entry(Boolean.class, Boolean.FALSE);
		Object o = same(Boolean.TRUE);
		sink(Optional.of(Boolean.TRUE));
		sink(Boolean.TRUE);
		hold(Boolean.TRUE);
		List<? extends Object> w = List.of(Boolean.TRUE);
		Supplier<Object> s = () -> Boolean.TRUE;
	}
}
