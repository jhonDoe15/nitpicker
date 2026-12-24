import re
from importlib import metadata

RELEASE = re.compile(r"(\d+)\.(\d+)\.(\d+)(?:[-+].*|\.?(?:a|b|rc|dev|post)\d.*)?")


def is_inside(release, span):
    before = span.get("before")
    return span["from"] <= release and (before is None or release < before)


def release_answer(spans, version):
    match = RELEASE.fullmatch(version or "")
    if match is None:
        return "unknown"
    release = [int(part) for part in match.groups()]
    return "holds" if any(is_inside(release, span) for span in spans) else "differs"


def installed_version(library):
    try:
        return metadata.version(library)
    except metadata.PackageNotFoundError:
        return None


def behaviour_answer(project, behaviour_id):
    behaviour = project.options.get("libraryBehaviours", {}).get(behaviour_id)
    if behaviour is None:
        return "unknown"

    def build(_):
        version = installed_version(behaviour["library"])
        if version is None:
            return behaviour["declared"]
        return release_answer(behaviour["spans"], version)

    return project.memo(("library-behaviour", behaviour_id), build)
