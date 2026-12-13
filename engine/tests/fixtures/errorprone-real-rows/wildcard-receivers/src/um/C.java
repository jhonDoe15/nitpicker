package um;

import java.util.Iterator;
import java.util.function.Function;

class C {
	static <T, U> Iterator<U> flatMap(Iterator<? extends T> input, Function<T, Iterator<? extends U>> fn) {
		return null;
	}

	static <T> Iterator<String> section(Iterator<T> items, Function<T, Iterator<String>> fn) {
		return flatMap(items, fn::apply);
	}

	static <T> Iterator<String> wild(Iterator<T> items, Function<T, Iterator<? extends String>> fn) {
		return flatMap(items, fn::apply);
	}
}
