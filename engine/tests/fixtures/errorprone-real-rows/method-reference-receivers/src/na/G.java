package na;

import java.util.function.Supplier;

import org.jspecify.annotations.Nullable;

class G {
	@Nullable String field;

	void local(@Nullable String s) {
		Supplier<Integer> f = s::length;
		take(s);
	}

	void field() {
		Supplier<Integer> f = field::length;
		take(field);
	}

	void take(String s) {
	}
}
