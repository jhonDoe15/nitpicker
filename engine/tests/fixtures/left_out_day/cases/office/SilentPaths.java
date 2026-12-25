package office;

import java.time.LocalDate;
import java.util.List;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/** A caller adds the day, so the service is right for it. */
@RestController
public class SilentPaths {
    private final SilentPathService service;

    public SilentPaths(SilentPathService service) {
        this.service = service;
    }

    @GetMapping("/refunds")
    public List<Payment> theOnlyCallerAddsTheDay(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.onlyCaller(from, to.plusDays(1));
    }

    @GetMapping("/refunds/one")
    public List<Payment> oneCallerAddsTheDay(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.twoCallers(from, to.plusDays(1));
    }

    @GetMapping("/refunds/two")
    public List<Payment> theOtherCallerDoesNot(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.twoCallers(from, to);
    }

    @GetMapping("/refunds/service")
    public List<Payment> theServiceAddsTheDay(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.addsTheDay(from.atStartOfDay(), to.atStartOfDay());
    }

    @GetMapping("/refunds/period")
    public List<Payment> thePeriodIsBuiltWithTheDayAfter(@RequestParam LocalDate from, @RequestParam LocalDate to) {
        return service.period(new Span(from, to.plusDays(1)));
    }

    public record Span(LocalDate from, LocalDate to) {}
}
