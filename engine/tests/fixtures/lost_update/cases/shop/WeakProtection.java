package shop;

import jakarta.persistence.EntityManager;
import jakarta.persistence.LockModeType;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionTemplate;

@Service
public class WeakProtection {
    private final Accounts accounts;
    private final Tickets tickets;
    private final Seats seats;
    private final Meters meters;
    private final EntityManager entities;
    private final JdbcTemplate jdbc;
    private final TransactionTemplate template;
    private final Strict strict;

    public WeakProtection(
            Accounts accounts,
            Tickets tickets,
            Seats seats,
            Meters meters,
            EntityManager entities,
            JdbcTemplate jdbc,
            TransactionTemplate template,
            Strict strict) {
        this.accounts = accounts;
        this.tickets = tickets;
        this.seats = seats;
        this.meters = meters;
        this.entities = entities;
        this.jdbc = jdbc;
        this.template = template;
        this.strict = strict;
    }

    @Transactional(isolation = Isolation.READ_COMMITTED)
    public void readCommitted(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
    }

    public void defaultTemplate(Long id, int amount) {
        template.executeWithoutResult(status -> {
            Account account = accounts.findById(id).orElseThrow();
            account.setCredits(account.getCredits() - amount); // reported
        });
    }

    @Transactional
    public void lockQueryAfterTheRead(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        accounts.findLocked(id);
        account.setCredits(account.getCredits() - amount); // reported
    }

    @Transactional
    public void lockedCopyAfterTheRead(Long id, int amount) {
        if (accounts.findById(id).orElseThrow().getCredits() < amount) {
            throw new IllegalStateException("Not enough credits");
        }
        Account account = accounts.findLocked(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
    }

    @Transactional
    public void lockAfterTheRead(Long id, int amount) {
        Account account = entities.find(Account.class, id);
        entities.lock(account, LockModeType.PESSIMISTIC_WRITE);
        account.setCredits(account.getCredits() - amount); // reported
    }

    @Transactional
    public void readAgainWithoutALock(Long id, int amount) {
        Account account = entities.find(Account.class, id);
        entities.refresh(account);
        account.setCredits(account.getCredits() - amount); // reported
    }

    public void nativeLockWithoutTransaction(Long id, int amount) {
        Account account = accounts.findForUpdate(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
        accounts.save(account);
    }

    public void sqlLockWithoutTransaction(Long id, int amount) {
        int credits = jdbc.queryForObject("select credits from account where id = ? for update", Integer.class, id);
        jdbc.update("update account set credits = ? where id = ?", credits - amount, id); // reported
    }

    public void ownCallSkipsTheProxy(Long id, int amount) {
        serializableButCalledFromInside(id, amount);
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    void serializableButCalledFromInside(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
        accounts.save(account);
    }

    @Transactional
    public void serializableJoinsTheOuterTransaction(Long id, int amount) {
        strict.joined(id, amount);
    }

    @Transactional
    public void updateQuerySkipsTheVersion(Long id, int amount) {
        Ticket ticket = tickets.findById(id).orElseThrow();
        tickets.putCredits(id, ticket.getCredits() - amount); // reported
    }

    @Transactional
    public void versionLeavesTheColumnOut(Long id, int amount) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.setCredits(meter.getCredits() + amount); // reported
    }

    public void comparedColumnsWithoutTransaction(Long id, int amount) {
        Seat seat = seats.findById(id).orElseThrow();
        seat.setCredits(seat.getCredits() - amount); // reported
        seats.save(seat);
    }
}
