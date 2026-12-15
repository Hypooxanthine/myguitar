# myguitar

Personal tools for guitar practice. The first one is a metronome.

## Language

**Tool**:
A self-contained practice function of myguitar, such as the metronome.
_Avoid_: module, feature, page

**Tempo**:
The playing speed, in quarter notes per minute (BPM), whatever the **Time signature**.

**Time signature**:
The indication, such as 4/4 or 6/8, that sets the content of a **Bar**.
_Avoid_: meter

**Bar**:
The repeating group set by the **Time signature**, whose start is accented.
_Avoid_: measure

**Beat**:
The main click of a **Bar**, lasting one unit of the **Time signature**'s denominator.
_Avoid_: pulse

**Subdivision**:
Each of the 2, 3 or 4 equal parts of a **Beat**.

**Tap tempo**:
Setting the **Tempo** by tapping on the keyboard or mouse, only while the metronome is stopped.

**Tap series**:
The consecutive taps of one rhythm, whose mean interval gives the **Tempo** in **Tap tempo**.

**Score**:
A piece of written music kept as a PDF document, whether standard notation, tablature or both.
_Avoid_: sheet, tab, partition

**Score header**:
The top of the **First page of music** of a **Score**: its title, its credits (the work it comes from, composers, arrangers, lyricists, transcribers) and how to play it, such as the tuning or the capo.
_Avoid_: page header, running header, title block

**Library**:
The collection of **Scores** that myguitar owns and organizes. A **Score** enters it only by **Import**.
_Avoid_: bank, catalog

**Import**:
Copying a PDF from the computer into the **Library**, which makes it a **Score**. The original file is left untouched. It starts with an **Import review**.

**Import review**:
The first step of an **Import**: myguitar examines the chosen files and folders and shows what the **Import** would do, for the user to adjust, then confirm or cancel. Nothing enters the **Library** before confirmation.

**Source**:
The file on the computer a **Score** was imported from, as it was named at **Import**.

**Reimport**:
Replacing the PDF of a **Score** with the current content of its **Source**. Its title, **Tags**, **Zoom**, **Scrolling**, **Pages per spread**, **Spread time**, **Annotations** and whether they are hidden are kept, those on pages the new PDF lacks hidden until a later **Reimport** brings the pages back; its **First page of music** is found again.

**Tag**:
A label the user attaches to **Scores** to group them. A **Score** can have any number of **Tags**.
_Avoid_: label, category

**Tag suggestion**:
A **Tag** that the **Import review** proposes for a file from the text of its PDF. Unlike the **Tags** taken from folder names, it is given to the **Score** only if the user accepts it. When an existing **Tag** is close to it, that **Tag** is suggested in its place.
_Avoid_: auto-tag, detected tag

**Title suggestion**:
The title printed in the **Score header** of a PDF, which the **Import review** proposes in place of the file name. The **Score** keeps the file name as its title unless the user accepts the suggestion.

**Similar tags**:
Two different **Tags** whose names look like a typo of each other, such as Bules and Blues. **Tags** that differ only by a number, such as FF II and FF III, are not similar.
_Avoid_: close tags, near tags

**Filter**:
The search, over the titles and the **Tag** names, and the selected **Tags**, that decide which **Scores** the **Library** shows.

**Shown score**:
A **Score** that matches the **Filter**.
_Avoid_: visible score, filtered score

**Tag order**:
How the **Filter** sorts its **Tags**: by name, or by the number of **Shown scores** that carry them, most first. Either way, the selected **Tags** come first, sorted by name, and the **Tags** that no **Shown score** carries come last, sorted by name.
_Avoid_: tag sort

**Last opened**:
The last moment a **Score** was opened from myguitar. Opening it outside myguitar does not count, nor does renaming, tagging or **Reimport**. A **Score** never opened from myguitar has none.
_Avoid_: last used, recent

**Order**:
How the **Library** sorts the **Shown scores**: by title from A to Z, or by **Last opened**, most recent first, then the never opened ones by title. Unlike the **Filter**, it never hides a **Score**.
_Avoid_: sort, filter

**Viewer**:
The **Tool** that shows a **Score** inside myguitar.
_Avoid_: reader, stand, player

**Open score**:
The one **Score** the **Viewer** shows, opened from the **Library**. Opening it again keeps its page; opening another **Score** starts at its **First page of music**. It stays open across restarts, until another **Score** replaces it or it leaves the **Library**.
_Avoid_: current score, active score

**Zoom**:
How large the **Viewer** shows the pages of a **Score**: **Whole page**, **Full width**, or a percentage of **Whole page**. It applies to a whole **Spread**. Each **Score** keeps its own.
_Avoid_: scale, magnification

**Whole page**:
The **Zoom** where the whole **Spread** fits in the **Viewer**: 100 %. A **Score** never zoomed has it.
_Avoid_: fit page

**Full width**:
The **Zoom** where the **Spread** fills the width of the **Viewer** and scrolls vertically.
_Avoid_: fit width

**Scrolling**:
How the **Viewer** moves from one page to the next: **Page by page**, or continuously through all the pages, either **Vertical** (pages one under the other) or **Horizontal** (pages side by side, the wheel moving sideways). Continuously, the page at the centre of the **Viewer** is the one it is on, and half a **Viewer** of empty space comes before the first page and after the last, so that the **Autoscroll** can bring them to the centre. Each **Score** keeps its own; a **Score** never set has **Page by page**.
_Avoid_: mode, layout, flow, margin (the white printed around the music of a page)

**Page by page**:
The **Scrolling** where the **Viewer** shows one **Spread** at a time. The wheel moves through it, and one more notch at its edge turns to the next or previous one.

**First page of music**:
The page of a **Score** where the music starts, past any **Cover pages**. myguitar finds it at **Import** and **Reimport** among the first three pages, or takes page 1; the user can change it.
_Avoid_: start page, first page

**Cover page**:
A page of a **Score** before its **First page of music**, such as a presentation page.
_Avoid_: intro page, title page

**Pages per spread**:
How many pages, from 1 to 4, the **Viewer** shows side by side. Each **Score** keeps its own; a **Score** never set shows 2.
_Avoid_: pages shown, two-up, book mode

**Spread**:
The pages the **Viewer** shows side by side, as many as **Pages per spread**. The **First page of music** always starts one; the **Cover pages** are grouped back from it, so the first **Spread** may lack pages, which leaves its left side empty. The last **Spread** may lack pages too, which leaves its right side empty. Turning a page moves by a whole **Spread**.
_Avoid_: double page, block

**Autoscroll**:
The **Viewer** moving by itself through a **Score**, one **Spread** every **Spread time**, until the user stops it or the **Score** ends. Only with **Vertical** or **Horizontal** **Scrolling**. Scrolling by hand moves it on without stopping it; opening another **Score**, showing another **Tool**, **Annotating**, **Back** or **Forward** stop it. It is always stopped when a **Score** opens.
_Avoid_: auto-scroll, play, playback

**Spread time**:
The number of whole seconds, from 1 to 600, the **Autoscroll** takes to move by one **Spread**, whatever its size and the **Zoom**. Each **Score** keeps its own; a **Score** never set has 60.
_Avoid_: scroll speed, speed, tempo

**Link**:
An area of a page of a **Score** that leads to another place in the same **Score** when followed. Following it keeps the **Zoom**, and puts that place at the top of the **Viewer** as far as it can scroll.
_Avoid_: anchor, hyperlink

**Annotation**:
A mark the user places on a page of a **Score** in the **Viewer**, a short text or a **Stroke**, which grows and shrinks with the page. myguitar keeps it apart from the PDF, which stays untouched, so it shows only in myguitar.
_Avoid_: note (a musical note), comment, memo

**Annotating**:
The state of the **Viewer** in which the pages take **Annotations** of the chosen **Annotation kind** and the **Annotations** can be changed; outside it they are only shown. It shows the **Annotations** if they were hidden, never runs together with the **Autoscroll**, and ends when another **Score** opens, another **Tool** shows, or with **Back** or **Forward**.
_Avoid_: edit mode, annotation mode

**Annotation kind**:
What **Annotating** places on a page, as the user chose: a text, where a click lands, a **Stroke**, with the **Pen**, or nothing, with the **Eraser**. myguitar keeps the last choice until it closes, and starts with text.
_Avoid_: tool (a **Tool** is the metronome or the **Viewer**), brush

**Pen**:
The **Annotation kind** that draws freehand on a page, in the **Color** and **Thickness** last chosen. myguitar keeps them until it closes, and starts with blue and medium.
_Avoid_: pencil, ink tool, brush

**Color**:
The color of a **Stroke**, picked from a fixed palette before drawing it. A **Stroke** keeps it.
_Avoid_: ink color

**Thickness**:
The width of a **Stroke**: fine, medium or thick, growing and shrinking with the page. A **Stroke** keeps it.
_Avoid_: size, brush size

**Stroke**:
An **Annotation** drawn with the **Pen** in one go, from pressing to releasing, a mere dot if the pointer did not move. It belongs to the page where it starts and stops at its edges.
_Avoid_: line, drawing, scribble, ink

**Eraser**:
The **Annotation kind** that removes each whole **Annotation** it passes over, never part of a **Stroke**.
_Avoid_: rubber, delete tool

**Undo**:
Taking back, while **Annotating**, the last change of the **Annotations** of the **Open score**: the creation, move, deletion or text edit of one, or all that one pass of the **Eraser** removed. Each **Score** keeps its own steps until myguitar closes; hiding the **Annotations** or **Annotating** itself are not steps.
_Avoid_: cancel, revert

**Redo**:
Doing again a step taken back by **Undo**. Any new change of an **Annotation** forgets the steps left to redo.

**Hidden annotations**:
A **Score** whose **Annotations** the **Viewer** does not show, as the user chose from the **Viewer**. Hiding them ends **Annotating**. Each **Score** keeps its own choice; a **Score** never set shows them.

**History**:
The sequence of **Tools** shown during a session, walked with **Back** and **Forward**. For the **Viewer**, each step also holds its **Open score** and where it was on the page, so **Back** can open a previous **Score** again. Only showing another **Tool**, opening a **Score**, or following a **Link** adds to it; it starts afresh at each launch, with the **Library** before the **Tool** shown.
_Avoid_: navigation stack, back stack

**Back**:
Showing again the step before the current one in the **History**, skipping any whose **Score** has left the **Library**. Opening a **Score** this way counts for its **Last opened**.

**Forward**:
Showing again the step left by **Back**. Showing another **Tool** after **Back** forgets it.
