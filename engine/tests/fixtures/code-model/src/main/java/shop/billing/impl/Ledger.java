package shop.billing.impl;

interface Ledger {
    long charge(String customer, long amount);

    void refund(String customer, long amount);

    long balance(String customer);

    void close(String customer, String reason);
}
