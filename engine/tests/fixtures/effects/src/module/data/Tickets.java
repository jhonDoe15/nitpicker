package data;

import data.model.Ticket;
import data.store.TicketRepository;
import java.util.ArrayList;
import java.util.List;

public class Tickets {
    private final TicketRepository tickets;

    public Tickets(TicketRepository tickets) {
        this.tickets = tickets;
    }

    public List<Ticket> titled(String title) {
        return tickets.findAnyByTitle(title);
    }

    public List<Ticket> open() {
        return tickets.findOpen();
    }

    public List<String> titles() {
        List<String> found = new ArrayList<>();
        for (Ticket ticket : tickets.findAll()) {
            if (!ticket.isDeleted()) {
                found.add(ticket.getTitle());
            }
        }
        return found;
    }

    public int count() {
        int total = 0;
        for (Ticket ticket : tickets.findAll()) {
            total += ticket.isDeleted() ? 0 : 1;
        }
        return total;
    }

    public boolean any() {
        for (Ticket ticket : tickets.findAll()) {
            if (!ticket.isDeleted()) {
                return true;
            }
        }
        return false;
    }

    public String first() {
        for (Ticket ticket : tickets.findAll()) {
            if (!ticket.isDeleted()) {
                return ticket.getTitle();
            }
        }
        return null;
    }

    public int lengths() {
        int total = 0;
        for (Ticket ticket : tickets.findAll()) {
            total += ticket.getTitle().length();
        }
        return total;
    }
}
