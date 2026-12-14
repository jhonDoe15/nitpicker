package shop.jobs;

/** A Thread subclass, whose thread dies with its values: ROUND is not reported. */
public class Worker extends Thread {
    private static final ThreadLocal<Integer> ROUND = new ThreadLocal<>();

    @Override
    public void run() {
        ROUND.set(1);
    }
}
