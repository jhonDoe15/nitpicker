package shop;

import org.springframework.stereotype.Service;

@Service
public class Ledger {
    private final Accounts accounts;

    public Ledger(Accounts accounts) {
        this.accounts = accounts;
    }

    void store(Account account) {
        accounts.save(account);
    }

    void add(Account account, int amount) {
        account.setCredits(account.getCredits() + amount); // reported
        accounts.save(account);
    }
}
