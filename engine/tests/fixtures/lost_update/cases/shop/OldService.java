package shop;

import org.springframework.stereotype.Service;

@Service
public class OldService {
    private final OldTickets tickets;
    private final OldAccounts accounts;

    public OldService(OldTickets tickets, OldAccounts accounts) {
        this.tickets = tickets;
        this.accounts = accounts;
    }

    @javax.transaction.Transactional
    public void compared(Long id, int amount) {
        OldTicket ticket = tickets.findById(id).orElseThrow();
        ticket.setCredits(ticket.getCredits() - amount);
    }

    @javax.transaction.Transactional
    public void versionOfAnotherLibrary(Long id, int amount) {
        OldAccount account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
    }
}
