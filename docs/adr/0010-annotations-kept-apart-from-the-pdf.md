# Annotations are kept apart from the PDF, one file per Score

The Annotations of a Score are saved in `Documents\myguitar\Library\<id>.annotations.json`, next to its `<id>.pdf`, versioned like every saved file (ADR 0009). The PDF is never written to, as ADR 0004 requires. Each Annotation is anchored to a page number and to a position given as a fraction of the page's width and height, so it follows the page through every Zoom, Spread and Scrolling, and its size is relative to the page too. Each Annotation carries its kind: a text, or a Stroke drawn with the Pen through points in the same page coordinates. Shapes are planned next and will use them too.

## Considered Options

- **Annotations written into the PDF** (standard PDF annotations): other PDF readers would show them, but a Reimport replaces the PDF and would erase them, PDFium is weak at writing, and the Library's PDFs would stop being exact copies of their Source.
- **Annotations inside `library.json`**, with the other per-Score settings: one file fewer, but ink strokes will make them large, and every change, while the user writes, would rewrite the whole Library index.
- **Positions in screen pixels or PDF points**: screen pixels change with the Zoom and the window; PDF points would work but tie the model to each page's size, where fractions make every page the same 0 to 1 square.

## Consequences

- Annotations show only in myguitar. An export that draws them into a copy of the PDF stays possible later.
- A Reimport keeps them untouched; those on pages the new PDF lacks are kept but not shown.
- Removing a Score from the Library removes its file of Annotations.
- Whether a Score's Annotations are shown is a per-Score setting like its Zoom, so it lives in `library.json`.
