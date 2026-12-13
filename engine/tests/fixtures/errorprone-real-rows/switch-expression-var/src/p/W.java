package p;
import java.util.function.Supplier;
import static p.E.*;
public class W {
	static <T> T randomFrom(T[] a) { return a[0]; }
	static <T> T other(T a, Supplier<T> s) { return s.get(); }
	void m() {
		var primary = randomFrom(E.values());
		var replica = switch (primary) {
			case UNASSIGNED, INITIALIZING -> UNASSIGNED;
			case STARTED -> randomFrom(E.values());
			case RELOCATING -> other(RELOCATING, () -> randomFrom(E.values()));
		};
		if (replica == UNASSIGNED) {
			return;
		}
		switch (replica) {
			case INITIALIZING -> System.out.println(1);
			case STARTED -> System.out.println(2);
			case RELOCATING -> System.out.println(3);
		}
	}
}
