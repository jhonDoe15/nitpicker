package fp;

import com.google.gson.Gson;

class Readers {
  Models.Shade parse(String text) {
    return Models.Shade.valueOf(text);
  }

  String show(Models.Printed printed) {
    return printed.name();
  }

  Models.ShelfConfig load(Gson gson, String json) {
    return gson.fromJson(json, Models.ShelfConfig.class);
  }

  String dumpExposed(Gson gson, Models.Exposed exposed) {
    return gson.toJson(exposed);
  }

  String dump(Gson gson, Models.Local local) {
    return gson.toJson(local);
  }
}
