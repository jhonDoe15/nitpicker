package rows;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Rows {
    private final Meters meters;
    private final Gates gates;
    private final Fixes fixes;

    public Rows(Meters meters, Gates gates, Fixes fixes) {
        this.meters = meters;
        this.gates = gates;
        this.fixes = fixes;
    }

    @Transactional
    public void madeInThisTransaction() {
        Meter made = meters.save(new Meter());
        welcome(made.id);
    }

    @Transactional
    public void madeWithAGivenId(Long id) {
        Meter made = new Meter();
        made.id = id;
        meters.save(made);
        welcome(id);
    }

    private void welcome(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins += 100;
        meters.save(meter);
    }

    @Transactional
    public void besidesANewRow(Long id) {
        meters.save(new Meter());
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins += 100; // reported
    }

    @Transactional
    public void readOrMade(Long id) {
        Meter meter = meters.findById(id).orElseGet(() -> meters.save(new Meter()));
        meter.coins += 100; // reported
        meters.save(meter);
    }

    @Transactional
    public void readOrMadeWithAGivenId(Long id) {
        Meter meter = meters.findById(id).orElseGet(() -> make(id));
        meter.coins += 100; // reported
        meters.save(meter);
    }

    private Meter make(Long id) {
        Meter made = new Meter();
        made.id = id;
        return meters.save(made);
    }

    @Transactional
    public void neverWritten(Long id) {
        Fixed fixed = fixes.findById(id).orElseThrow();
        fixed.coins += 1;
    }

    @Transactional
    public void deletedAfterwards(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins -= 1;
        meters.delete(meter);
    }

    @Transactional
    public void deletedWhenEmpty(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins -= 1; // reported
        if (meter.coins == 0) {
            meters.delete(meter);
        }
    }

    @Transactional
    public void putBack(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        int coins = meter.coins;
        meter.coins = coins + 1;
        System.out.println(meter);
        meter.coins = coins;
    }

    public void cursor(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.lastScannedBlock = Math.min(meter.lastScannedBlock + 100, 1000);
        meters.save(meter);
    }

    public void replacedByTheRequest(Long id, int given) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.total = Math.max(given, meter.total - meter.free);
        meters.save(meter);
    }

    public void neverBelowZero(Long id, int amount) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.free = Math.max(0, meter.free - amount); // reported
        meters.save(meter);
    }

    public void neverAboveALimit(Long id, int amount, int most) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.total = Math.min(most, meter.total + amount); // reported
        meters.save(meter);
    }

    @Transactional
    public void behindTheLockOfAnotherRow(Long id, String name) {
        gates.findByName(name).orElseThrow();
        Meter meter = meters.findById(Long.valueOf(name.trim())).orElseThrow();
        meter.coins += 1;
    }

    @Transactional
    public void behindTheLockOfAnUnrelatedRow(Long id, String name) {
        gates.findByName(name).orElseThrow();
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins += 1; // reported
    }
}
