import json
import sys
import warnings

from structure_metrics import file_entries


def spans_of(project, relative):
    try:
        functions, _ = file_entries(project, relative)
    except (OSError, SystemExit):
        return []
    return [
        {"file": relative, "name": entry["name"], "start": entry["start"], "end": entry["end"]}
        for entry in functions
    ]


def main():
    warnings.simplefilter("ignore")
    request = json.load(sys.stdin)
    json.dump([span for file in request["files"] for span in spans_of(request["root"], file)], sys.stdout)


if __name__ == "__main__":
    main()
