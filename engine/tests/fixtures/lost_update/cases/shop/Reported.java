package shop;

import java.math.BigDecimal;
import java.util.List;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Reported {
    private final Accounts accounts;
    private final Ledger ledger;

    public Reported(Accounts accounts, Ledger ledger) {
        this.accounts = accounts;
        this.ledger = ledger;
    }

    public void savedWithoutTransaction(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
        accounts.save(account);
    }

    @Transactional
    public void savedInTransaction(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
        accounts.save(account);
    }

    @Transactional
    public void changedInTransaction(Long id) {
        Account account = accounts.findById(id).orElseThrow();
        account.setFailedLogins(account.getFailedLogins() + 1); // reported
    }

    @jakarta.transaction.Transactional
    public void changedInJakartaTransaction(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() + amount); // reported
    }

    @Transactional
    public void money(Long id, BigDecimal amount) {
        Account account = accounts.findById(id).orElseThrow();
        if (account.getBalance().compareTo(amount) < 0) {
            throw new IllegalStateException("Not enough money");
        }
        account.setBalance(account.getBalance().subtract(amount)); // reported
        accounts.save(account);
    }

    public void savedAndFlushed(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() + amount); // reported
        accounts.saveAndFlush(account);
    }

    public void throughAVariable(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        int left = account.getCredits() - amount;
        if (left < 0) {
            throw new IllegalStateException("Not enough credits");
        }
        account.setName("spent");
        account.setCredits(left); // reported
        accounts.save(account);
    }

    public void neverBelowZero(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(Math.max(0, account.getCredits() - amount)); // reported
        accounts.save(account);
    }

    public void methodOfTheEntity(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.spend(amount); // reported
        accounts.save(account);
    }

    @Transactional
    public void methodOfTheEntityInTransaction(Long id, int amount) {
        accounts.findById(id).orElseThrow().spend(amount); // reported
    }

    public void foundByAnotherColumn(String name, int amount) {
        Account account = accounts.findByName(name).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
        accounts.save(account);
    }

    public void eachOfAList(Long parent, int bonus) {
        List<Account> found = accounts.findByParentId(parent);
        for (Account account : found) {
            account.setCredits(account.getCredits() + bonus); // reported
        }
        accounts.saveAll(found);
    }

    public void inALambda(Long id, int amount) {
        accounts.findById(id).ifPresent(account -> {
            account.setCredits(account.getCredits() - amount); // reported
            accounts.save(account);
        });
    }

    @Transactional
    public void throughARelation(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.getParent().setCredits(account.getParent().getCredits() - amount); // reported
    }

    public void onOneBranch(Long id, int amount, boolean isPaid) {
        Account account = accounts.findById(id).orElseThrow();
        if (isPaid) {
            account.setCredits(account.getCredits() - amount); // reported
        }
        accounts.save(account);
    }

    public void loadedByAHelper(Long id, int amount) {
        Account account = load(id);
        account.setCredits(account.getCredits() - amount); // reported
        accounts.save(account);
    }

    public void storedByAHelper(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
        ledger.store(account);
    }

    public void changedByAHelper(Long id, int amount) {
        ledger.add(load(id), amount);
    }

    private Account load(Long id) {
        return accounts.findById(id).orElseThrow();
    }
}
