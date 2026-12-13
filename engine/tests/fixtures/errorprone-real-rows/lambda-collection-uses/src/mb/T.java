package mb;

import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.function.Supplier;

class T {
	static void run(Runnable r) {
	}

	static <V> V call(Supplier<V> s) {
		return s.get();
	}

	void a() {
		Map<String, Boolean> map = new HashMap<>();
		run(() -> map.put(null, true));
	}

	void b() {
		Set<String> set = new HashSet<>();
		run(() -> set.add(null));
	}

	void c() {
		Set<String> set = new HashSet<>();
		call(() -> set.add(null));
	}

	void d() {
		Set<String> set = new HashSet<>();
		run(() -> {
			set.add(null);
		});
	}
}
