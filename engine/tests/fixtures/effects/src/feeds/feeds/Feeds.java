package feeds;

import java.util.List;
import org.springframework.data.repository.Repository;

public class Feeds {
    public interface Picks extends Repository<String, Long> {
        List<Long> pick(List<Long> first, List<Long> second, List<Long> third);
    }

    private final Picks repository;

    public Feeds(Picks repository) {
        this.repository = repository;
    }

    public void resultsFeedResults(List<Long> ids, int turn) {
        for (Long id : ids) {
            List<Long> x = ids;
            List<Long> y = ids;
            List<Long> z = ids;
            if (turn == 0) x = repository.pick(x, y, z);
            if (turn > 0) y = repository.pick(y, x, z);
            if (turn < 0) z = repository.pick(z, y, x);
            if (turn == 1) x = repository.pick(x, y, z);
            if (turn > 1) y = repository.pick(y, x, z);
            if (turn < 1) z = repository.pick(z, y, x);
            if (turn == 2) x = repository.pick(x, y, z);
            if (turn > 2) y = repository.pick(y, x, z);
            if (turn < 2) z = repository.pick(z, y, x);
            if (turn == 3) x = repository.pick(x, y, z);
            if (turn > 3) y = repository.pick(y, x, z);
            if (turn < 3) z = repository.pick(z, y, x);
            if (turn == 4) x = repository.pick(x, y, z);
            if (turn > 4) y = repository.pick(y, x, z);
            if (turn < 4) z = repository.pick(z, y, x);
            if (turn == 5) x = repository.pick(x, y, z);
            if (turn > 5) y = repository.pick(y, x, z);
            if (turn < 5) z = repository.pick(z, y, x);
            if (turn == 6) x = repository.pick(x, y, z);
            if (turn > 6) y = repository.pick(y, x, z);
            if (turn < 6) z = repository.pick(z, y, x);
            if (turn == 7) x = repository.pick(x, y, z);
            if (turn > 7) y = repository.pick(y, x, z);
            if (turn < 7) z = repository.pick(z, y, x);
            if (turn == 8) x = repository.pick(x, y, z);
            if (turn > 8) y = repository.pick(y, x, z);
            if (turn < 8) z = repository.pick(z, y, x);
            if (turn == 9) x = repository.pick(x, y, z);
            if (turn > 9) y = repository.pick(y, x, z);
            if (turn < 9) z = repository.pick(z, y, x);
            if (turn == 10) x = repository.pick(x, y, z);
            if (turn > 10) y = repository.pick(y, x, z);
            if (turn < 10) z = repository.pick(z, y, x);
            if (turn == 11) x = repository.pick(x, y, z);
            if (turn > 11) y = repository.pick(y, x, z);
            if (turn < 11) z = repository.pick(z, y, x);
            if (turn == 12) x = repository.pick(x, y, z);
            if (turn > 12) y = repository.pick(y, x, z);
            if (turn < 12) z = repository.pick(z, y, x);
            if (turn == 13) x = repository.pick(x, y, z);
            if (turn > 13) y = repository.pick(y, x, z);
            if (turn < 13) z = repository.pick(z, y, x);
            if (turn == 14) x = repository.pick(x, y, z);
            if (turn > 14) y = repository.pick(y, x, z);
            if (turn < 14) z = repository.pick(z, y, x);
            if (turn == 15) x = repository.pick(x, y, z);
            if (turn > 15) y = repository.pick(y, x, z);
            if (turn < 15) z = repository.pick(z, y, x);
            if (turn == 16) x = repository.pick(x, y, z);
            if (turn > 16) y = repository.pick(y, x, z);
            if (turn < 16) z = repository.pick(z, y, x);
            if (turn == 17) x = repository.pick(x, y, z);
            if (turn > 17) y = repository.pick(y, x, z);
            if (turn < 17) z = repository.pick(z, y, x);
            if (turn == 18) x = repository.pick(x, y, z);
            if (turn > 18) y = repository.pick(y, x, z);
            if (turn < 18) z = repository.pick(z, y, x);
            if (turn == 19) x = repository.pick(x, y, z);
            if (turn > 19) y = repository.pick(y, x, z);
            if (turn < 19) z = repository.pick(z, y, x);
            if (turn == 20) x = repository.pick(x, y, z);
            if (turn > 20) y = repository.pick(y, x, z);
            if (turn < 20) z = repository.pick(z, y, x);
            if (turn == 21) x = repository.pick(x, y, z);
            if (turn > 21) y = repository.pick(y, x, z);
            if (turn < 21) z = repository.pick(z, y, x);
            if (turn == 22) x = repository.pick(x, y, z);
            if (turn > 22) y = repository.pick(y, x, z);
            if (turn < 22) z = repository.pick(z, y, x);
            if (turn == 23) x = repository.pick(x, y, z);
            if (turn > 23) y = repository.pick(y, x, z);
            if (turn < 23) z = repository.pick(z, y, x);
            if (turn == 24) x = repository.pick(x, y, z);
            if (turn > 24) y = repository.pick(y, x, z);
            if (turn < 24) z = repository.pick(z, y, x);
            if (turn == 25) x = repository.pick(x, y, z);
            if (turn > 25) y = repository.pick(y, x, z);
            if (turn < 25) z = repository.pick(z, y, x);
            if (turn == 26) x = repository.pick(x, y, z);
            if (turn > 26) y = repository.pick(y, x, z);
            if (turn < 26) z = repository.pick(z, y, x);
            if (turn == 27) x = repository.pick(x, y, z);
            if (turn > 27) y = repository.pick(y, x, z);
            if (turn < 27) z = repository.pick(z, y, x);
            if (turn == 28) x = repository.pick(x, y, z);
            if (turn > 28) y = repository.pick(y, x, z);
            if (turn < 28) z = repository.pick(z, y, x);
            if (turn == 29) x = repository.pick(x, y, z);
            if (turn > 29) y = repository.pick(y, x, z);
            if (turn < 29) z = repository.pick(z, y, x);
            if (turn == 30) x = repository.pick(x, y, z);
            if (turn > 30) y = repository.pick(y, x, z);
            if (turn < 30) z = repository.pick(z, y, x);
            if (turn == 31) x = repository.pick(x, y, z);
            if (turn > 31) y = repository.pick(y, x, z);
            if (turn < 31) z = repository.pick(z, y, x);
            if (turn == 32) x = repository.pick(x, y, z);
            if (turn > 32) y = repository.pick(y, x, z);
            if (turn < 32) z = repository.pick(z, y, x);
            if (turn == 33) x = repository.pick(x, y, z);
            if (turn > 33) y = repository.pick(y, x, z);
            if (turn < 33) z = repository.pick(z, y, x);
            if (turn == 34) x = repository.pick(x, y, z);
            if (turn > 34) y = repository.pick(y, x, z);
            if (turn < 34) z = repository.pick(z, y, x);
            if (turn == 35) x = repository.pick(x, y, z);
            if (turn > 35) y = repository.pick(y, x, z);
            if (turn < 35) z = repository.pick(z, y, x);
            if (turn == 36) x = repository.pick(x, y, z);
            if (turn > 36) y = repository.pick(y, x, z);
            if (turn < 36) z = repository.pick(z, y, x);
            if (turn == 37) x = repository.pick(x, y, z);
            if (turn > 37) y = repository.pick(y, x, z);
            if (turn < 37) z = repository.pick(z, y, x);
            if (turn == 38) x = repository.pick(x, y, z);
            if (turn > 38) y = repository.pick(y, x, z);
            if (turn < 38) z = repository.pick(z, y, x);
            if (turn == 39) x = repository.pick(x, y, z);
            if (turn > 39) y = repository.pick(y, x, z);
            if (turn < 39) z = repository.pick(z, y, x);
            repository.pick(x, y, z);
        }
    }
}
