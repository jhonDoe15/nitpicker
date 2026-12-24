package p;

class Coordinates {
    String artifact(String coordinates) {
        return coordinates.split(":")[1];
    }

    String version(String gav) {
        return gav.split(":")[2] + gav.trim();
    }

    String both(String coordinates) {
        String[] parts = coordinates.split(":");
        return parts[0] + parts[1]; // reported
    }

    String value(String header) {
        return header.split(":")[1]; // reported
    }

    String setting(String coordinates) {
        return coordinates.split("=")[1]; // reported
    }
}
