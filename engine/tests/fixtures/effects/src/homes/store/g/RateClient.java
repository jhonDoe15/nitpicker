package g;

public class RateClient {
    private final int rate = 2;

    public int findRate(int id) {
        return id * rate;
    }

    public Object findQuoted(int id) {
        return Thread.currentThread().getName() + id;
    }
}
