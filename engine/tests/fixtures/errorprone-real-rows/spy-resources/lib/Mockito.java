package org.mockito;

import org.mockito.stubbing.Answer;
import org.mockito.stubbing.OngoingStubbing;
import org.mockito.stubbing.Stubber;

public class Mockito {
	public static <T> T mock(Class<T> type) {
		return null;
	}

	public static <T> T spy(T object) {
		return object;
	}

	public static Stubber doAnswer(Answer<?> answer) {
		return null;
	}

	public static Stubber doReturn(Object value) {
		return null;
	}

	public static <T> OngoingStubbing<T> when(T call) {
		return null;
	}
}
