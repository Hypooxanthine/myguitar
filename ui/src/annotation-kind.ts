// The Annotation kind, and the Color and Thickness of the Pen, chosen
// last, kept while myguitar runs: the Viewer goes away whenever another
// Tool shows.
import type { Color, Thickness } from "./backend";
import type { AnnotationKind } from "./shortcuts";

export const chosen: {
  kind: AnnotationKind;
  color: Color;
  thickness: Thickness;
} = { kind: "text", color: "blue", thickness: "medium" };
