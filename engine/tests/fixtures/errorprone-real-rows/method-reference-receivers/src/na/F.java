package na;

import java.util.Objects;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import java.util.concurrent.atomic.AtomicReference;
import java.util.stream.Stream;

class F {
	private final AtomicReference<ConcurrentMap<String, Object>> componentsMap = new AtomicReference<>(new ConcurrentHashMap<>());

	void invalidate(int type, String... ids) {
		if (type == 0) {
			componentsMap.getAndSet(new ConcurrentHashMap<>());
		} else if (type == 1) {
			Stream.of(ids).map(componentsMap.get()::remove).filter(Objects::nonNull).forEach(Object::hashCode);
			propagate(componentsMap.get(), ids);
		} else {
			propagate(componentsMap.get(), ids);
		}
	}

	void message(Exception e) {
		detail("reason", e.getMessage());
	}

	void detail(String key, String value) {
	}

	private void propagate(ConcurrentMap<String, Object> map, String... ids) {
	}
}
