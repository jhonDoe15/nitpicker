package bank;

public interface Payments {
    void pay(Long id, int amount);

    void payStrictly(Long id, int amount);

    void payUnderALock(Long id, int amount);
}
