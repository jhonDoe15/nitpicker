package shop.billing.impl;

import shop.billing.Billing;

public class BillingImpl implements Billing {
    private final Ledger ledger;
    private int scale;

    public BillingImpl(Ledger ledger) {
        this.ledger = ledger;
        this.scale = 100;
    }

    @Override
    public long charge(String customer, long amount) {
        return ledger.charge(customer, amount);
    }

    @Override
    public void refund(String customer, long amount) {
        ledger.refund(customer, amount);
    }

    @Override
    public long balance(String customer) {
        return ledger.balance(customer);
    }

    @Override
    public void close(String customer, String reason) {
        ledger.close(customer, reason);
    }

    @Override
    public String toString() {
        return "billing";
    }

    public long rounded(long amount) {
        return Math.round(amount);
    }

    public void scaled(int factor) {
        scale = factor * scale;
    }
}
