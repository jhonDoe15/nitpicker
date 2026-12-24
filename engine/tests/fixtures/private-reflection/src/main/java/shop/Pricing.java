package shop;

public class Pricing extends Base {
    private int rate;
    int open;

    private int round(int amount) {
        return amount;
    }

    int total(int amount) {
        return round(amount);
    }
}
