import java.util.ArrayList;
import java.util.List;

class Copies {
    record Batch(List<String> items) {}

    List<Batch> returned(List<List<String>> groups, List<String> shared) {
        return groups.stream().map(group -> {
            for (String item : group) {
                if (item.isEmpty()) {
                    return new Batch(List.copyOf(shared));
                }
            }
            return new Batch(group);
        }).toList();
    }

    void broken(List<Batch> out, List<String> samples, List<String> shared) {
        for (String sample : samples) {
            if (sample.isEmpty()) {
                out.add(new Batch(List.copyOf(shared)));
                break;
            }
        }
    }

    void everyPass(List<Batch> out, List<String> samples, List<String> shared) {
        for (String sample : samples) {
            out.add(new Batch(List.copyOf(shared)));
        }
    }

    void continues(List<Batch> out, List<String> samples, List<String> shared) {
        for (String sample : samples) {
            if (!sample.isEmpty()) {
                out.add(new Batch(List.copyOf(shared)));
                continue;
            }
        }
    }

    void switchBreak(List<Batch> out, List<String> samples, List<String> shared) {
        for (String sample : samples) {
            switch (sample) {
                case "a": {
                    out.add(new Batch(List.copyOf(shared)));
                    break;
                }
                default:
            }
        }
    }

    List<List<Batch>> perElement(List<String> samples, List<String> shared) {
        return List.of(samples.stream().map(sample -> {
            return new Batch(List.copyOf(shared));
        }).toList());
    }
}
