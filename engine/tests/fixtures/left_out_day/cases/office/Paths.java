package office;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/** The day, its first moment and the query are in different methods. */
@RestController
public class Paths {
    private final PathService service;

    public Paths(PathService service) {
        this.service = service;
    }

    @GetMapping("/payments")
    public List<Payment> convertedByTheHandler(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.inside(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    @GetMapping("/payments/days")
    public List<Payment> convertedByTheService(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.days(from, to);
    }

    @GetMapping("/payments/helper")
    public List<Payment> convertedByAHelper(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.inside(startOf(from), startOf(to)); // reported
    }

    @GetMapping("/payments/first")
    public List<Payment> oneOfTwoCallers(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.fromTwoPages(from, to);
    }

    @GetMapping("/payments/second")
    public List<Payment> theOtherCaller(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.fromTwoPages(from, to);
    }

    private static LocalDateTime startOf(LocalDate day) {
        return day.atStartOfDay();
    }
}
