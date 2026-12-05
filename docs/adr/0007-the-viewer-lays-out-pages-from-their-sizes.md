# The Viewer lays out every page from its size, and renders only those near the view

With **Two pages** and continuous **Scrolling**, the Viewer shows several pages at once, and a Score may have hundreds. When a Score opens, the backend reads the size of every page from the PDF without rendering any (PDFium reads it from the page dictionary) and sends them in the view. The UI computes the whole layout from these sizes: where each page, **Spread** and gap lies, at the **Zoom**, so the scrollbars are right from the start and a point of the Score can be scrolled to before any image arrives. It then asks `score://` only for the pages in sight and one view beyond, each rendered at most 4096 pixels a side, and refines the pages in sight with the regions of ADR 0006. Pages that leave the view are dropped and rendered again when they come back. The cost is a larger view (two numbers per page) and a page shown white for a moment when scrolling fast.

## Considered Options

- **Rendering every page when the Score opens**: no white page while scrolling, but seconds of rendering and hundreds of MB for a long Score at a high Zoom.
- **Learning each page's proportions from its first image**, as the Viewer did for one page: the layout would shift as images arrive, and the scrollbars would be wrong until every page was seen.
- **One image of the whole strip or Spread, composed in the backend**: one request per move, but an image the size of the whole Score, and the cache of single pages lost.
