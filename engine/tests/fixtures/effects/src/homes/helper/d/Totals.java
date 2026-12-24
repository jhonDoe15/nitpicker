package d;

import g.RateClient;

public class Totals {
    private RateClient rates;

    public int sum(int[] ids) {
        int total = 0;
        for (int id : ids) {
            total += rates.findRate(id);
        }
        return total;
    }

    public void quoted(int[] ids) {
        for (int id : ids) {
            rates.findQuoted(id);
        }
    }
}
