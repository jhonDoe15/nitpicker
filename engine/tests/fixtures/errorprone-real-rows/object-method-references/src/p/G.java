package p;
import com.google.errorprone.annotations.CheckReturnValue;
import java.util.*;
import java.util.function.*;
public class G {
	@CheckReturnValue
	public static class Builder<K, V> {
		public Builder<K, V> put(K k, V v) { return this; }
		public V remove(K k) { return null; }
	}
	static <T> T randomFrom(Collection<T> c) { return c.iterator().next(); }
	static <T> T other(Predicate<T> p, Supplier<T> s) { return s.get(); }
	static String pid() { return "a"; }
	static Integer table() { return 1; }
	void m(Builder<String, Integer> builder, Set<String> existing, int k) {
		switch (k) {
			case 1 -> {
				final var project = randomFrom(existing);
				builder.put(project, 2);
			}
			case 2 -> {
				final var project = other(existing::contains, G::pid);
				final var routingTable = table();
				builder.put(project, routingTable);
			}
			default -> {
				final var project = randomFrom(existing);
				builder.remove(project);
			}
		}
	}
}
