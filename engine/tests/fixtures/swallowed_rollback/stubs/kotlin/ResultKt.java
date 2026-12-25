package kotlin;

public final class ResultKt {
    private ResultKt() {}

    public static Object createFailure(Throwable cause) {
        return cause;
    }

    public static void throwOnFailure(Object result) {}
}
