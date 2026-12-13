package u;

import java.util.function.Consumer;

@FunctionalInterface
public interface Throwing<T> extends Consumer<T> {
	void acceptWithException(T t) throws Exception;

	@Override
	default void accept(T t) {
		try {
			acceptWithException(t);
		}
		catch (Exception ex) {
			throw new RuntimeException(ex);
		}
	}
}
