package office;

import java.time.LocalDate;

/** The body of a request. The end of the billing period is already the day after. */
public class Filter {
    private LocalDate from;
    private LocalDate to;
    private LocalDate billedTo;

    public LocalDate getFrom() {
        return from;
    }

    public void setFrom(LocalDate from) {
        this.from = from;
    }

    public LocalDate getTo() {
        return to;
    }

    public void setTo(LocalDate to) {
        this.to = to;
    }

    public LocalDate getDayAfter() {
        return to.plusDays(1);
    }

    public LocalDate getBilledTo() {
        return billedTo;
    }

    public void setBilledTo(LocalDate last) {
        this.billedTo = last.plusDays(1);
    }
}
