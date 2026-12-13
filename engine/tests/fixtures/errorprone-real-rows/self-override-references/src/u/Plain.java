package u;

public interface Plain extends Runnable {
	void runWithException() throws Exception;

	@Override
	default void run() {
	}
}
