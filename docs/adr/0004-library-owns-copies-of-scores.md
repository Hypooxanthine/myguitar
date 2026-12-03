# The Library owns copies of the Scores, stored as opaque PDFs and PDF only

Scores are imported, that is copied, into `Documents\myguitar\Library`, each as `<id>.pdf`, and one `library.json` holds their title, Tags, import date and source path. The originals stay untouched. Owning the copies lets myguitar attach metadata (Tags) that cannot be lost when the user moves or renames files elsewhere, and leaves it free to organize the Scores itself. The folder sits in Documents so the user can back it up; it is not meant to be browsed by hand.

## Considered Options

- **Reference a user-chosen folder in place**: no duplicate files and the user's folders stay the organization, but metadata breaks as soon as a file is moved or renamed outside the app.
- **Readable file names (`Title.pdf`)**: easier to recover by hand, but every title change renames a file and names can collide.
- **An internal score format converted from PDF**: would enable playback or transposition, but optical music recognition of tablature is unreliable and months of work; the PDF stays opaque.
