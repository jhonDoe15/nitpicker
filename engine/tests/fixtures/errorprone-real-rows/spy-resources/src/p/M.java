package p;
import static org.mockito.Mockito.*;
public class M {
	public static class Ctx implements AutoCloseable {
		public boolean isCancelled() { return false; }
		public void close() {}
	}
	void a() throws Exception {
		try (Ctx context = spy(new Ctx())) {
			doAnswer(invocation -> invocation.callRealMethod()).when(context).isCancelled();
		}
	}
	void b() throws Exception {
		Ctx context = spy(new Ctx());
		doAnswer(invocation -> invocation.callRealMethod()).when(context).isCancelled();
	}
	void c() throws Exception {
		Ctx context = mock(Ctx.class);
		doAnswer(invocation -> true).when(context).isCancelled();
		doReturn(true).when(context).isCancelled();
	}
}
