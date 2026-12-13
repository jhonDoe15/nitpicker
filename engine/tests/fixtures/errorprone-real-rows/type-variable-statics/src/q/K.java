package q;

import java.util.Collection;
import java.util.Comparator;
import java.util.Map;
import java.util.Optional;
import java.util.function.Supplier;
import java.util.stream.Collectors;
import java.util.stream.Stream;

class K<T> {
	static class Model {
		static final Comparator<Model> comparator = Comparator.comparing(Object::hashCode);
	}

	static class Holder<M extends Model> {
		Stream<M> sorted(Stream<M> s) {
			return s.sorted(M.comparator);
		}
	}

	private Optional<T> defaultValue;

	private final Class<T> expected = null;

	@SuppressWarnings("unchecked")
	void defaults() {
		if (Boolean.class.equals(expected)) {
			defaultValue = Optional.of((T) Boolean.FALSE);
		}
	}

	String[] split(String domain) {
		String emailDomain = domain.toLowerCase();
		String[] parts = emailDomain.split("\\.");
		return parts;
	}

	void run(boolean build) {
		Supplier<Void> sanitize = () -> {
			return null;
		};
		if (build) {
			sanitize.get();
		} else {
			sanitize.get();
		}
		Supplier<String> named = () -> "";
		named.get();
	}

	@SuppressWarnings({"rawtypes", "unchecked"})
	void map(Object values, Map<String, Object> jsonObject) {
		Collection collectionValues = values instanceof Collection ? (Collection) values : Stream.of(values).collect(Collectors.toSet());
		collectionValues.add("x");
	}
}
