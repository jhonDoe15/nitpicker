package y;

import java.time.Period;
import java.util.function.Function;

import org.jspecify.annotations.Nullable;

enum E {
	A(null, null);

	private final @Nullable Function<Period, Integer> intValue;

	private final @Nullable Logm logMethod;

	E(@Nullable Function<Period, Integer> intValue, @Nullable Logm logMethod) {
		this.intValue = intValue;
		this.logMethod = logMethod;
	}

	interface Logm {
		void log(Object o);
	}
}
