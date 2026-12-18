public class TallyStarted {
    private int started;
    private int counted;

    {
        Runnable later = () -> counted++;
        new Thread(later).start();
    }

    public TallyStarted() {
        new Thread(() -> started++).start();
    }

    public synchronized int started() { // R
        return started;
    }

    public synchronized int counted() { // R
        return counted;
    }
}
