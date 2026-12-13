package r;

import java.util.Collection;

@SuppressWarnings({"rawtypes", "unchecked"})
class P {
	void take(Collection c) {
	}

	void a(Object values) {
		take(values instanceof Collection ? (Collection) values : null);
	}

	Collection b(Object values) {
		return values instanceof Collection ? (Collection) values : null;
	}

	Object d(Object values) {
		Collection c = values instanceof Collection ? ((Collection) values) : null;
		return c;
	}

	Object e(Object values) {
		Collection c;
		c = values instanceof Collection ? (Collection) values : null;
		return c;
	}
}
