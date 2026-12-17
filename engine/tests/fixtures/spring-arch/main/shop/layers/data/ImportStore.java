package shop.layers.data;

import org.springframework.stereotype.Repository;
import org.springframework.stereotype.Service;

@Repository
public class ImportStore {
  long share(long part, long whole) {
    return ImportJob.share(part, whole);
  }

  String read() {
    return Services.lookup().read(null);
  }
}

@Service
class ImportJob {
  static long share(long part, long whole) {
    return part * 100 / whole;
  }
}

class Services {
  static LayerService lookup() {
    return null;
  }
}
