package shop.jobs;

/** A command whose thread ends with main: RUN is not reported. */
public class Batch {
    private static final ThreadLocal<String> RUN = new ThreadLocal<>();

    public static void main(String[] args) {
        RUN.set(args[0]);
    }
}
