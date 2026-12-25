package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Versioned {
    private final Tickets tickets;
    private final Invoices invoices;
    private final Seats seats;
    private final VersionedQuotas versionedQuotas;
    private final VersionedPages versionedPages;

    public Versioned(
            Tickets tickets,
            Invoices invoices,
            Seats seats,
            VersionedQuotas versionedQuotas,
            VersionedPages versionedPages) {
        this.tickets = tickets;
        this.invoices = invoices;
        this.seats = seats;
        this.versionedQuotas = versionedQuotas;
        this.versionedPages = versionedPages;
    }

    @Transactional
    public void version(Long id, int amount) {
        Ticket ticket = tickets.findById(id).orElseThrow();
        ticket.setCredits(ticket.getCredits() - amount);
    }

    public void versionWithoutTransaction(Long id, int amount) {
        Ticket ticket = tickets.findById(id).orElseThrow();
        ticket.setCredits(ticket.getCredits() - amount);
        tickets.save(ticket);
    }

    @Transactional
    public void versionOfTheBaseClass(Long id, int amount) {
        Invoice invoice = invoices.findById(id).orElseThrow();
        invoice.setPaid(invoice.getPaid() + amount);
    }

    @Transactional
    public void comparedColumns(Long id, int amount) {
        Seat seat = seats.findById(id).orElseThrow();
        seat.setCredits(seat.getCredits() - amount);
    }

    public void versionOfAMapper(Long id, int amount) {
        VersionedQuota quota = versionedQuotas.selectById(id);
        quota.setCredits(quota.getCredits() - amount);
        if (versionedQuotas.updateById(quota) == 0) {
            throw new IllegalStateException("Try again");
        }
    }

    public void versionOfADocument(Long id) {
        VersionedPage page = versionedPages.findById(id).orElseThrow();
        page.setCredits(page.getCredits() + 1);
        versionedPages.save(page);
    }
}
