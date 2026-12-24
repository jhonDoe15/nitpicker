package demo;

import java.util.List;

/** A query in a branch that always leaves the loops runs once; one a pass can follow runs per item. */
public class Leaving {
    private final NoteRepository notes;

    public Leaving(NoteRepository notes) {
        this.notes = notes;
    }

    public Note found(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                return notes.findById(note.id);
            }
        }
        return null;
    }

    public Note thrown(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                throw new IllegalStateException(notes.findById(note.id).text);
            }
        }
        return null;
    }

    public Note broken(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                notes.findById(note.id);
                break;
            }
        }
        return null;
    }

    public Note eitherWay(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                Note row = notes.findById(note.id);
                if (row == null) {
                    return note;
                } else {
                    return row;
                }
            }
        }
        return null;
    }

    public Note innerSwitch(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                switch (note.text) {
                    case "a":
                        notes.findById(note.id);
                        break;
                    default:
                        check(note);
                }
                return note;
            }
        }
        return null;
    }

    public Note innerLoop(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                notes.findById(note.id);
                for (Note other : all) {
                    if (other == note) {
                        continue;
                    }
                    check(other);
                }
                return note;
            }
        }
        return null;
    }

    public Note rethrown(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                try {
                    return notes.findById(note.id);
                } catch (IllegalStateException failure) {
                    throw new IllegalArgumentException(failure);
                }
            }
        }
        return null;
    }

    public Note caughtThenReturned(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                try {
                    notes.findById(note.id);
                } catch (IllegalStateException failure) {
                    check(note);
                }
                return note;
            }
        }
        return null;
    }

    public Note inCase(List<Note> all) {
        for (Note note : all) {
            switch (note.text) {
                case "a":
                    notes.findById(note.id);
                    return note;
                default:
                    check(note);
            }
        }
        return null;
    }

    public Note nestedReturn(List<List<Note>> groups) {
        outer:
        for (List<Note> group : groups) {
            for (Note note : group) {
                if (note.id == 1) {
                    notes.findById(note.id);
                    return note;
                }
            }
        }
        return null;
    }

    public Note nestedLabel(List<List<Note>> groups) {
        outer:
        for (List<Note> group : groups) {
            for (Note note : group) {
                if (note.id == 1) {
                    notes.findById(note.id);
                    break outer;
                }
            }
        }
        return null;
    }

    public Note finallyBeforeReturn(List<Note> all) {
        for (Note note : all) {
            try {
                check(note);
            } finally {
                notes.findById(note.id);
            }
            return note;
        }
        return null;
    }

    public Note everyNote(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                notes.findById(note.id);
            }
        }
        return null;
    }

    public Note continued(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                notes.findById(note.id);
                continue;
            }
        }
        return null;
    }

    public Note sometimesContinued(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                if (notes.findById(note.id) == null) {
                    continue;
                }
                return note;
            }
        }
        return null;
    }

    public Note sometimesReturned(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                Note row = notes.findById(note.id);
                if (row != null) {
                    return row;
                }
            }
        }
        return null;
    }

    public Note asked(List<Note> all) {
        for (Note note : all) {
            if (notes.findById(note.id) != null) {
                return note;
            }
        }
        return null;
    }

    public Note caughtAndGoesOn(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                try {
                    check(notes.findById(note.id));
                    throw new IllegalStateException();
                } catch (IllegalStateException failure) {
                    check(note);
                }
            }
        }
        return null;
    }

    public Note caughtAndContinued(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                try {
                    notes.findById(note.id);
                } catch (IllegalStateException failure) {
                    continue;
                }
                return note;
            }
        }
        return null;
    }

    public Note fallsThrough(List<Note> all) {
        for (Note note : all) {
            switch (note.text) {
                case "a":
                    notes.findById(note.id);
                case "b":
                    continue;
                default:
                    return note;
            }
        }
        return null;
    }

    public Note brokenSwitch(List<Note> all) {
        for (Note note : all) {
            switch (note.text) {
                case "a":
                    notes.findById(note.id);
                    break;
                default:
                    return note;
            }
        }
        return null;
    }

    public Note inFinally(List<Note> all) {
        for (Note note : all) {
            if (note.id == 1) {
                try {
                    return notes.findById(note.id);
                } finally {
                    if (note.text == null) {
                        continue;
                    }
                }
            }
        }
        return null;
    }

    public Note finallyAfterContinue(List<Note> all) {
        for (Note note : all) {
            try {
                if (note.id != 1) {
                    continue;
                }
            } finally {
                notes.findById(note.id);
            }
            return note;
        }
        return null;
    }

    public Note finallyAfterCatch(List<Note> all) {
        for (Note note : all) {
            try {
                check(note);
            } catch (IllegalStateException blank) {
                continue;
            } finally {
                notes.findById(note.id);
            }
            return note;
        }
        return null;
    }

    public Note nestedBreak(List<List<Note>> groups) {
        outer:
        for (List<Note> group : groups) {
            for (Note note : group) {
                if (note.id == 1) {
                    notes.findById(note.id);
                    break;
                }
            }
        }
        return null;
    }

    public Note nestedContinue(List<List<Note>> groups) {
        outer:
        for (List<Note> group : groups) {
            for (Note note : group) {
                if (note.id == 1) {
                    notes.findById(note.id);
                    continue outer;
                }
            }
        }
        return null;
    }

    public void perGroup(List<List<Note>> groups) {
        groups.forEach(group -> {
            for (Note note : group) {
                if (note.id == 1) {
                    notes.findById(note.id);
                    return;
                }
            }
        });
    }

    private static void check(Note note) {
        if (note.text == null) {
            throw new IllegalStateException("blank text");
        }
    }
}
