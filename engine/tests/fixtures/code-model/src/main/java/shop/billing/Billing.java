package shop.billing;

public interface Billing {
    long charge(String customer, long amount);

    void refund(String customer, long amount);

    long balance(String customer);

    void close(String customer, String reason);
}
