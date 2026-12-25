package shop;

import java.math.BigDecimal;
import java.time.LocalDate;
import java.time.YearMonth;
import java.util.List;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class SalesController {
    private final SalesReports reports;

    public SalesController(SalesReports reports) {
        this.reports = reports;
    }

    @GetMapping("/sales")
    public List<Order> list(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return reports.placed(from, to);
    }

    @GetMapping("/sales/revenue")
    public BigDecimal revenue(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return reports.revenue(from, to);
    }

    @GetMapping("/sales/month")
    public SalesReports.Month month(@RequestParam YearMonth month) {
        return reports.month(month);
    }

    @GetMapping("/sales/count")
    public long count(@RequestParam LocalDate from, @RequestParam(required = false) LocalDate to) {
        return reports.count(from, to == null ? LocalDate.now() : to);
    }

    @GetMapping("/sales/deliveries")
    public List<Order> deliveries(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return reports.deliveries(from, to);
    }

    @PostMapping("/sales/delivery")
    public void deliver(@RequestParam Long id, @RequestParam LocalDate day) {
        reports.deliver(id, day);
    }
}
