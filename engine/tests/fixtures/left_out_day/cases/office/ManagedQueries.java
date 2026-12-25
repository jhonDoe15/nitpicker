package office;

import jakarta.persistence.EntityManager;
import java.time.LocalDate;
import java.util.List;

/** Queries whose parameters are set one by one. */
public class ManagedQueries {
    private static final String INSIDE = "select p from Payment p where p.paidAt >= :from and p.paidAt <= :to";
    private static final String BEFORE = "select p from Payment p where p.paidAt >= :from and p.paidAt < :to";
    private final EntityManager manager;

    public ManagedQueries(EntityManager manager) {
        this.manager = manager;
    }

    public List<Payment> inside(LocalDate from, LocalDate to) {
        return manager.createQuery(INSIDE, Payment.class)
                .setParameter("from", from.atStartOfDay())
                .setParameter("to", to.atStartOfDay()) // reported
                .getResultList();
    }

    public List<Payment> openEnd(LocalDate from, LocalDate to) {
        return manager.createQuery(BEFORE, Payment.class)
                .setParameter("from", from.atStartOfDay())
                .setParameter("to", to.atStartOfDay())
                .getResultList();
    }
}
