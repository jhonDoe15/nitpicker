package p;

class Templates {
  String fill(String address) {
    return "Dear " + address.substring(0, address.indexOf('@'));
  }
}
