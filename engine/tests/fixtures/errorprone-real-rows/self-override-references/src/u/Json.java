package u;

import java.util.function.Consumer;

class Json<T> {
	interface Extractor<T, R> {
		R extract(T value);
	}

	interface ValueExtractor<T> {
		T get(Object o);

		default <R> ValueExtractor<R> as(Extractor<T, R> extractor) {
			return (o) -> extractor.extract(get(o));
		}
	}

	private ValueExtractor<? extends T> valueExtractor;

	private ValueExtractor<T> exact;

	@SuppressWarnings("unchecked")
	<R> void as(Extractor<T, R> extractor) {
		ValueExtractor<R> a = (ValueExtractor<R>) this.valueExtractor.as(extractor::extract);
		ValueExtractor<R> b = this.exact.as(extractor::extract);
	}

	private void each(Throwing<String> consumer) {
		each("x", consumer::accept);
		take(consumer::accept);
		plain(consumer::accept);
	}

	private void plainUse(Plain p) {
		plain2(p::run);
	}

	private void each(String s, Throwing<String> consumer) {
	}

	private void take(Consumer<String> consumer) {
	}

	private void plain(Throwing<String> consumer) {
	}

	private void plain2(Plain consumer) {
	}
}
