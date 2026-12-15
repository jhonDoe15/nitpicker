package shop.scope;

/** An instance setter, which a subclass may override so that a null call clears nothing: current is reported. */
public class Account {
    private static final ThreadLocal<Account> current = new ThreadLocal<>();

    public void setCurrent(Account account) {
        current.set(account);
    }

    static void clear(Account account) {
        account.setCurrent(null);
    }
}
