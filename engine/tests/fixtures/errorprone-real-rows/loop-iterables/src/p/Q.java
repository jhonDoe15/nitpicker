package p;
import java.util.*;
public class Q {
	static class Topic { int partitions() { return 0; } String name() { return ""; } }
	static void take(String a, int b) {}
	static void boxed(String a, Integer b) {}
	void a(Topic t, Map<String, Integer> counts) {
		take(t.name(), t.partitions() == 0 ? counts.get(t.name()) : t.partitions());
	}
	void b(Topic t, Map<String, Integer> counts) {
		boxed(t.name(), t.partitions() == 0 ? counts.get(t.name()) : 1);
	}
	void c(Map<String, Set<String>> source, Set<String> ids) {
		ids.forEach(id -> {
			for (String s : source.get(id)) {
				System.out.println(s);
			}
			boolean in = source.get(id).contains("x");
		});
	}
	void d(Map<String, Set<String>> source, String id) {
		for (String s : source.get(id)) {
			System.out.println(s);
		}
		boolean in = source.get(id).contains("x");
	}
}
