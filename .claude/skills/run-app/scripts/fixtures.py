# Writes test PDFs for driving myguitar, with no library: pages that print
# their number, landscape pages, Links between pages, an invalid PDF, a
# duplicate, and subfolders that become Tags.
#   python fixtures.py <folder>
# makes <folder>/files (to pick with Import files) and <folder>/folder (to
# pick with Import folders). Titles start with "Zz Test" to sort apart.
import os
import shutil
import sys

A4 = (595, 842)
LANDSCAPE = (842, 595)


def pdf(path, pages, links=None, label=""):
    """Writes a PDF of `pages` [(width, height)] in points. `links` maps a
    page index to [((left, bottom, right, top), target index, top or None)]."""
    links = links or {}
    objects = []

    def add(body):
        objects.append(body)
        return len(objects)

    font = add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    contents = []
    for index, (width, height) in enumerate(pages):
        number = index + 1
        text = (
            f"BT /F1 60 Tf 60 {height / 2:.0f} Td ({label}Page {number}) Tj ET\n"
            f"BT /F1 20 Tf 60 {height - 60:.0f} Td (Top of page {number}) Tj ET\n"
            f"BT /F1 20 Tf 60 40 Td (Bottom of page {number}) Tj ET\n"
        )
        for (left, bottom, right, top), target, _ in links.get(index, []):
            text += f"{left} {bottom} {right - left} {top - bottom} re S\n"
            text += f"BT /F1 16 Tf {left + 5} {bottom + 8} Td (Go to {target + 1}) Tj ET\n"
        data = text.encode()
        contents.append(add(b"<< /Length %d >>\nstream\n%s\nendstream" % (len(data), data)))

    # Numbers of the objects still to come: pages, annotations, page tree.
    page_ids = list(range(len(objects) + 1, len(objects) + 1 + len(pages)))
    next_id = page_ids[-1] + 1
    annotations, page_annotations = [], {}
    for index in range(len(pages)):
        page_annotations[index] = []
        for rect, target, top in links.get(index, []):
            top = pages[target][1] if top is None else top
            annotations.append(
                b"<< /Type /Annot /Subtype /Link /Rect [%d %d %d %d] /Border [0 0 0]"
                b" /Dest [%d 0 R /XYZ 0 %d 0] >>" % (*rect, page_ids[target], top)
            )
            page_annotations[index].append(next_id)
            next_id += 1
    tree_id = next_id
    for index, (width, height) in enumerate(pages):
        ids = page_annotations[index]
        annots = b" /Annots [%s]" % b" ".join(b"%d 0 R" % i for i in ids) if ids else b""
        add(
            b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 %d %d]"
            b" /Resources << /Font << /F1 %d 0 R >> >> /Contents %d 0 R%s >>"
            % (tree_id, width, height, font, contents[index], annots)
        )
    for annotation in annotations:
        add(annotation)
    kids = b" ".join(b"%d 0 R" % i for i in page_ids)
    add(b"<< /Type /Pages /Kids [%s] /Count %d >>" % (kids, len(pages)))
    catalog = add(b"<< /Type /Catalog /Pages %d 0 R >>" % tree_id)

    out = b"%PDF-1.4\n"
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    out += b"".join(b"%010d 00000 n \n" % offset for offset in offsets)
    out += b"trailer\n<< /Size %d /Root %d 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (
        len(objects) + 1, catalog, xref)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as file:
        file.write(out)


if __name__ == "__main__":
    root = sys.argv[1]
    # Page 1 links to page 3 (landscape) and to the middle of page 5; page 5 back to 1.
    pdf(f"{root}/files/Zz Test Links.pdf", [A4, A4, LANDSCAPE, A4, A4], links={
        0: [((60, 600, 260, 640), 2, None), ((300, 600, 500, 640), 4, 300)],
        4: [((60, 600, 260, 640), 0, None)],
    })
    pdf(f"{root}/files/Zz Test Seven.pdf", [A4] * 7, label="Seven ")
    with open(f"{root}/files/Zz Test Broken.pdf", "w") as file:
        file.write("this is not a pdf\n")
    # Tags from subfolders: a typo of “Final Fantasy”, and a number apart.
    pdf(f"{root}/folder/Final Fantsy/Zz Test Typo.pdf", [A4], label="Typo ")
    pdf(f"{root}/folder/FF XVII/Zz Test Number.pdf", [A4], label="Number ")
    pdf(f"{root}/folder/Zz Test Untagged.pdf", [A4], label="Untagged ")
    shutil.copy(f"{root}/files/Zz Test Seven.pdf", f"{root}/folder/Zz Test Seven copy.pdf")
    print("made", root)
