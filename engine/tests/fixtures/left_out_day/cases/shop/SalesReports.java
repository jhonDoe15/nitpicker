package shop;

import java.math.BigDecimal;
import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.YearMonth;
import java.time.ZoneId;
import java.util.List;
import org.springframework.stereotype.Service;

@Service
public class SalesReports {
    private static final ZoneId ZONE = ZoneId.of("Europe/Berlin");
    private final Orders orders;
    private final Clock clock;

    public SalesReports(Orders orders, Clock clock) {
        this.orders = orders;
        this.clock = clock;
    }

    public record Month(BigDecimal revenue, long placed, long days) {}

    public List<Order> placed(LocalDate from, LocalDate to) {
        return orders.findByPlacedAtBetween(startOf(from), startOf(to)); // reported
    }

    public BigDecimal revenue(LocalDate from, LocalDate to) {
        return orders.revenue(startOf(from), startOf(to.plusDays(1)));
    }

    public Month month(YearMonth month) {
        LocalDate first = month.atDay(1);
        LocalDate last = month.atEndOfMonth();
        BigDecimal revenue = orders.revenue(startOf(first), startOf(last)); // reported
        long placed = orders.countPlaced(startOf(first), startOf(last.plusDays(1)));
        long days = Duration.between(first.atStartOfDay(), last.atStartOfDay()).toDays() + 1;
        return new Month(revenue, placed, days);
    }

    public long count(LocalDate from, LocalDate to) {
        Instant start = startOf(from);
        Instant end = startOf(to); // reported
        return orders.countPlaced(start, end);
    }

    public List<Order> lastSevenDays() {
        LocalDate today = LocalDate.now(clock);
        return orders.findByPlacedAtBetween(startOf(today.minusDays(7)), startOf(today));
    }

    public List<Order> deliveries(LocalDate from, LocalDate to) {
        return orders.findByDeliverOnBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public void deliver(Long id, LocalDate day) {
        Order order = orders.findById(id).orElseThrow();
        order.setDeliverOn(day.atStartOfDay());
        orders.save(order);
    }

    private static Instant startOf(LocalDate day) {
        return day.atStartOfDay(ZONE).toInstant();
    }
}
