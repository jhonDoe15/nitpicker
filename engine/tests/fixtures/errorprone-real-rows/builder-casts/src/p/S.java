package p;
import java.util.function.Consumer;
public class S {
	static void value(CharSequence c) { System.out.println(c); }
	static void consume(Consumer<String> c) { c.accept("x"); }
	void a() {
		StringBuilder sb = new StringBuilder("hello");
		value((CharSequence) sb);
	}
	void b() {
		final StringBuilder builder = new StringBuilder();
		consume(builder::append);
		System.out.println(builder.toString());
	}
	void c() {
		StringBuilder sb = new StringBuilder("hello");
		value(sb);
	}
}
