// Every agent is named for a real butterfly, and its wings wear that species' markings the way a naturalist's plate
// was coloured by hand: flat washes the page's words still show through, and the darker marks laid over them.
// Logo units (geometry.ts), drawn on the left wings; the right wings are their mirror. A species not drawn here
// keeps the plain paper wings.

import { FORE_D, HIND_D, sample, type Pt } from "./geometry";

export const PAPER = "#FDF6EC", PLUM = "#3A0E1A";
// the words on the wings: the book's red on paper, plum on a light wash, the paper's cream on a dark one
const RED = "rgba(163,45,37,.82)", DARK = "rgba(58,14,26,.58)", LIGHT = "rgba(253,246,236,.74)";

// each outline's four curves: forewing costa, apex, outer margin, inner margin; hindwing top, rim, foot, side
const curves = (d: string) => {
  const [m, ...cs] = d.replace(/\s*Z$/, "").split(" C");
  let p = m.slice(1);
  return cs.map(c => { const s = `M${p} C${c}`; p = c.trim().split(" ").at(-1)!; return s; });
};
const [COSTA, APEX, OUTER, INNER] = curves(FORE_D), [TOP, RIM, FOOT, SIDE] = curves(HIND_D);
const FORE_MID: Pt = [-420, -480], HIND_MID: Pt = [-300, 250], FORE_BASE: Pt = [-20, -85], HIND_BASE: Pt = [-20, 15];

const pts = (v: number[]) => v.map((n, i) => (i % 2 ? "," : i ? " L" : "M") + n).join("");
const wash = (c: string) => `<rect x="-800" y="-1000" width="800" height="1700" fill="${c}"/>`;
const dot = (c: string, x: number, y: number, r: number, o = 1) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${c}"${o < 1 ? ` fill-opacity="${o}"` : ""}/>`;
const eye = (x: number, y: number, ...rings: [string, number][]) => rings.map(([c, r]) => dot(c, x, y, r)).join("");
const line = (c: string, w: number, v: number[]) => `<path d="${pts(v)}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"/>`;
const pane = (c: string, v: number[]) => `<path d="${pts(v)}Z" fill="${c}"/>`;
// a band w deep along these edges: the stroke is centred on the outline and the wing's clip keeps its inner half
const edge = (c: string, w: number, ...segs: string[]) => `<path d="${segs.join(" ")}" fill="none" stroke="${c}" stroke-width="${w * 2}" stroke-linecap="round" stroke-linejoin="round"/>`;

/** n points spaced evenly along the curves, each set in by `inset` toward `mid`. */
function along(segs: string[], n: number, inset: number, mid: Pt): Pt[] {
  const p = sample(segs.join(" "), 40), at = [0];
  for (let i = 1; i < p.length; i++) at.push(at[i - 1] + Math.hypot(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]));
  return Array.from({ length: n }, (_, k) => {
    const [x, y] = p[at.findIndex(a => a >= at.at(-1)! * (k + 0.5) / n)], d = Math.hypot(mid[0] - x, mid[1] - y) || 1;
    return [Math.round(x + (mid[0] - x) * inset / d), Math.round(y + (mid[1] - y) * inset / d)] as Pt;
  });
}
const spots = (c: string, r: number, inset: number, n: number, mid: Pt, ...segs: string[]) => along(segs, n, inset, mid).map(([x, y]) => dot(c, x, y, r)).join("");
const trace = (c: string, w: number, inset: number, mid: Pt, ...segs: string[]) => line(c, w, along(segs, 30, inset, mid).flat());
const teeth = (c: string, n: number, inset: number, s: number, mid: Pt, ...segs: string[]) => along(segs, n, inset, mid).map(([x, y]) => {
  const d = Math.hypot(x - mid[0], y - mid[1]) || 1, u = (x - mid[0]) / d, v = (y - mid[1]) / d;
  return pane(c, [x + u * s, y + v * s, x - u * s * 0.4 - v * s * 0.55, y - v * s * 0.4 + u * s * 0.55, x - u * s * 0.4 + v * s * 0.55, y - v * s * 0.4 - u * s * 0.55].map(Math.round));
}).join("");
const veins = (c: string, w: number, base: Pt, n: number, ...segs: string[]) =>
  `<path d="${along(segs, n, 0, base).map(([x, y]) => `M${base} L${x},${y}`).join("")}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round"/>`;

/** Per species: the ink its words are set in (and the hindwing's, where that wing is another colour), a glass wing's
 *  paper opacity, and each wing's marks as [washes under the words, marks over them]. */
export type Species = { ink: string; hindInk?: string; glass?: number; fore: [string, string]; hind: [string, string] };

const ORANGE = "#E9893A", BLUE = "#3E7BC6", SULPHUR = "#EBD45E", NEAR_BLACK = "#2B1E1F", ADMIRAL = "#E2552F", RUST = "#A83A2C",
  UMBER = "#4A2B27", GLASS_FRAME = "#3E2621", RINGLET = "#4D362B", RING = "#E3C26A", PUPIL = "#1C1414", ATLAS = "#9B4A2C",
  OCHRE = "#D7A44C", WINDOW = "#F6E8D2", COMMA = "#D8772F", BLOTCH = "#4A2620", MARGIN = "#7A3C22",
  YELLOW = "#F0D36A", SKY = "#6F8FD0", SCARLET = "#D9412F";

export const SPECIES: Record<string, Species> = {
  // orange, black veins and margins with white dots, pale spots in the black tip
  monarch: { ink: DARK,
    fore: [wash(ORANGE), veins(PLUM, 15, FORE_BASE, 12, COSTA, APEX, OUTER, INNER) + edge(PLUM, 34, COSTA) + edge(PLUM, 95, APEX, OUTER) +
      edge(PLUM, 30, INNER) + dot(PLUM, -650, -930, 220) + spots(PAPER, 13, 50, 10, FORE_MID, OUTER) +
      dot(PAPER, -575, -872, 22) + dot(PAPER, -616, -820, 19) + dot(PAPER, -540, -905, 17)],
    hind: [wash(ORANGE), veins(PLUM, 15, HIND_BASE, 8, RIM, FOOT) + edge(PLUM, 85, RIM, FOOT) + edge(PLUM, 26, TOP, SIDE) +
      spots(PAPER, 12, 44, 11, HIND_MID, RIM, FOOT)] },
  // blue, a wide black margin with a few white spots near the tip
  morpho: { ink: LIGHT,
    fore: [wash(BLUE), edge(PLUM, 60, COSTA) + edge(PLUM, 165, APEX, OUTER) + edge(PLUM, 24, INNER) +
      dot(PAPER, -584, -865, 20) + dot(PAPER, -610, -780, 18) + dot(PAPER, -627, -692, 16)],
    hind: [wash(BLUE), edge(PLUM, 105, RIM, FOOT) + edge(PLUM, 20, TOP) + spots(PAPER, 10, 52, 7, HIND_MID, RIM, FOOT)] },
  // sulphur yellow, one small orange spot on each wing
  brimstone: { ink: DARK,
    fore: [wash(SULPHUR), dot("#E2862F", -400, -520, 30) + edge("#C9A441", 9, APEX, OUTER)],
    hind: [wash(SULPHUR), dot("#E2862F", -330, 240, 28) + edge("#C9A441", 9, RIM, FOOT)] },
  // white, the forewing's outer half orange with a grey tip and a black spot
  "orange-tip": { ink: RED,
    fore: [dot("#EE8B36", -650, -930, 470), dot("#5D504D", -650, -935, 125) + dot(PLUM, -430, -560, 24)],
    hind: ["", ""] },
  // black, a red band across the forewing and white spots at its tip, a red border on the hindwing
  "red-admiral": { ink: LIGHT,
    fore: [wash(NEAR_BLACK) + line(ADMIRAL, 115, [-190, -660, -700, -320]),
      dot(PAPER, -560, -880, 32) + dot(PAPER, -612, -800, 24) + dot(PAPER, -515, -830, 20) + dot(PAPER, -655, -715, 17)],
    hind: [wash(NEAR_BLACK) + edge(ADMIRAL, 78, RIM, FOOT), edge(NEAR_BLACK, 12, RIM, FOOT) + spots(PLUM, 11, 40, 5, HIND_MID, RIM, FOOT)] },
  // rust red, a great eye on each wing: cream, black and blue above, black and blue in grey below
  peacock: { ink: LIGHT,
    fore: [wash(RUST), edge(UMBER, 38, APEX, OUTER) + edge(UMBER, 30, INNER) +
      eye(-575, -830, ["#EBD29A", 160], ["#2A1D21", 124], ["#6574B8", 94], ["#2A1D21", 40])],
    hind: [wash(RUST) + dot(UMBER, -20, 15, 250), edge(UMBER, 34, RIM, FOOT) + eye(-400, 255, ["#8E8178", 118], ["#221819", 100], ["#5E6FB3", 56], ["#221819", 24])] },
  // clear wings in dark frames, a white bar near the tip, a thin orange line round the hindwing
  glasswing: { ink: DARK, glass: 0.34,
    fore: [line(PAPER, 72, [-430, -850, -700, -640]), edge(GLASS_FRAME, 44, COSTA) + edge(GLASS_FRAME, 72, APEX, OUTER) + edge(GLASS_FRAME, 38, INNER)],
    hind: ["", edge("#D3702F", 80, RIM, FOOT) + edge(GLASS_FRAME, 62, RIM, FOOT) + edge(GLASS_FRAME, 26, TOP, SIDE)] },
  // white, black spots on the forewing, red eyes ringed in black on the hindwing, a pale glassy margin
  apollo: { ink: RED,
    fore: [edge("#E1DAD0", 58, APEX, OUTER),
      dot(PLUM, -250, -500, 33) + dot(PLUM, -335, -640, 38) + dot(PLUM, -500, -705, 34) + dot(PLUM, -565, -515, 29) + dot(PLUM, -420, -330, 30)],
    hind: ["",
      eye(-330, 140, [PLUM, 80], [SCARLET, 63], [PAPER, 18]) + eye(-435, 335, [PLUM, 72], [SCARLET, 56], [PAPER, 16]) + dot(PLUM, -205, 430, 22)] },
  // dark brown, small eyes ringed in yellow, a pale fringe
  ringlet: { ink: LIGHT,
    fore: [wash(RINGLET), edge("#D8CBBA", 9, APEX, OUTER) + eye(-575, -610, [RING, 40], [PUPIL, 29], [PAPER, 9]) + eye(-610, -480, [RING, 34], [PUPIL, 25], [PAPER, 8])],
    hind: [wash(RINGLET), edge("#D8CBBA", 9, RIM, FOOT) + eye(-470, 225, [RING, 44], [PUPIL, 32], [PAPER, 10]) +
      eye(-455, 385, [RING, 40], [PUPIL, 29], [PAPER, 9]) + eye(-335, 470, [RING, 34], [PUPIL, 24], [PAPER, 8])] },
  // rust, a clear triangular window in each wing, an ochre tip, an ochre hem dotted in black
  atlas: { ink: LIGHT,
    fore: [wash(ATLAS) + dot(OCHRE, -650, -930, 255) + pane(WINDOW, [-370, -580, -318, -495, -415, -478]), edge("#6B3220", 48, APEX, OUTER)],
    hind: [wash(ATLAS) + pane(WINDOW, [-298, 172, -252, 240, -342, 252]) + edge("#C9944F", 70, RIM, FOOT), spots(PLUM, 12, 35, 8, HIND_MID, RIM, FOOT)] },
  // orange-brown, scattered dark blotches, a darker margin
  comma: { ink: DARK,
    fore: [wash(COMMA), dot(BLOTCH, -280, -560, 48) + dot(BLOTCH, -385, -695, 40) + dot(BLOTCH, -230, -400, 33) + dot(BLOTCH, -470, -470, 40) +
      dot(BLOTCH, -560, -625, 30) + dot(BLOTCH, -335, -300, 28) + edge(MARGIN, 52, APEX, OUTER) + edge(MARGIN, 22, INNER, COSTA)],
    hind: [wash(COMMA), dot(BLOTCH, -230, 140, 44) + dot(BLOTCH, -350, 250, 38) + dot(BLOTCH, -200, 330, 30) + dot(BLOTCH, -455, 190, 28) + edge(MARGIN, 52, RIM, FOOT)] },
  // yellow, a black base and black bars on the leading edge, a black margin with yellow moons, blue and a red eye below
  swallowtail: { ink: DARK,
    fore: [wash(YELLOW), veins(PLUM, 10, FORE_BASE, 12, COSTA, APEX, OUTER, INNER) + dot(PLUM, -20, -85, 92) + line(PLUM, 55, [-50, -330, -175, -250]) +
      line(PLUM, 55, [-130, -520, -255, -440]) + line(PLUM, 50, [-260, -690, -385, -610]) + edge(PLUM, 32, COSTA) + edge(PLUM, 128, APEX, OUTER) +
      spots(YELLOW, 21, 70, 8, FORE_MID, APEX, OUTER)],
    hind: [wash(YELLOW), veins(PLUM, 10, HIND_BASE, 8, RIM, FOOT) + edge(PLUM, 118, RIM, FOOT) + spots(SKY, 23, 66, 6, HIND_MID, RIM, FOOT) +
      spots(YELLOW, 17, 20, 8, HIND_MID, RIM, FOOT) + eye(-165, 440, [SCARLET, 46], [PLUM, 18])] },
  // the guests' species, so a lent agent wears its own butterfly from its first page
  // salmon, a black tip crossed by a white bar, black blotches across the middle, a row of black dots below
  "painted-lady": { ink: DARK,
    fore: [wash("#EA9A5E"), dot(PLUM, -650, -930, 245) + line(PAPER, 40, [-525, -760, -640, -705]) + dot(PAPER, -585, -880, 24) + dot(PAPER, -625, -805, 18) +
      dot(PAPER, -545, -880, 15) + dot(PLUM, -330, -560, 52) + dot(PLUM, -420, -470, 46) + dot(PLUM, -505, -390, 38) + dot(PLUM, -255, -640, 34) + edge(PLUM, 22, OUTER, INNER)],
    hind: [wash("#EA9A5E"), spots(PLUM, 20, 75, 5, HIND_MID, RIM, FOOT) + edge(PLUM, 24, RIM, FOOT) + dot(PLUM, -260, 40, 34) + dot(PLUM, -380, 90, 28)] },
  // tawny, dark borders with pale squares inside them, the male's black brand across the forewing
  skipper: { ink: DARK,
    fore: [wash("#D68A3E"), edge("#5A3A22", 85, APEX, OUTER) + edge("#5A3A22", 34, COSTA) + line(PLUM, 30, [-250, -380, -420, -560]) + spots("#F2C77E", 20, 120, 5, FORE_MID, OUTER)],
    hind: [wash("#D68A3E"), edge("#5A3A22", 90, RIM, FOOT) + edge("#5A3A22", 30, TOP) + spots("#F2C77E", 20, 125, 4, HIND_MID, RIM, FOOT)] },
  // smoky brown, a purple sheen at the forewing's base, an orange eye at the hindwing's corner
  hairstreak: { ink: LIGHT,
    fore: [wash("#4B4249") + dot("#7C69B5", -230, -330, 230), edge("#2B2328", 22, APEX, OUTER)],
    hind: [wash("#4B4249"), eye(-175, 450, ["#E58A2E", 48], [PLUM, 20]) + edge("#2B2328", 22, RIM, FOOT)] },
  // a bright copper forewing spotted black with a brown border, a brown hindwing hemmed in copper
  copper: { ink: DARK, hindInk: LIGHT,
    fore: [wash("#E8702A"), edge("#4E3224", 60, APEX, OUTER) + edge("#4E3224", 26, COSTA) + dot(PLUM, -300, -560, 30) + dot(PLUM, -380, -660, 26) + dot(PLUM, -420, -480, 28) +
      dot(PLUM, -520, -560, 24) + dot(PLUM, -560, -430, 22) + dot(PLUM, -470, -300, 24) + dot(PLUM, -330, -420, 22) + dot(PLUM, -610, -700, 20)],
    hind: [wash("#4E3224") + edge("#E8702A", 80, RIM, FOOT), edge("#4E3224", 14, RIM, FOOT) + spots(PLUM, 11, 40, 6, HIND_MID, RIM, FOOT)] },
  // orange, chequered with rows of black spots and dashes, a fine black hem
  fritillary: { ink: DARK,
    fore: [wash("#E58C3C"), spots(PLUM, 14, 35, 9, FORE_MID, APEX, OUTER) + spots(PLUM, 18, 110, 8, FORE_MID, APEX, OUTER) + spots(PLUM, 22, 190, 7, FORE_MID, APEX, OUTER) +
      dot(PLUM, -260, -470, 22) + line(PLUM, 18, [-200, -400, -290, -330]) + line(PLUM, 18, [-260, -560, -350, -480]) + edge(PLUM, 14, APEX, OUTER)],
    hind: [wash("#E58C3C"), spots(PLUM, 13, 35, 9, HIND_MID, RIM, FOOT) + spots(PLUM, 17, 105, 7, HIND_MID, RIM, FOOT) + spots(PLUM, 15, 180, 5, HIND_MID, RIM, FOOT) + edge(PLUM, 14, RIM, FOOT)] },
  // black, a row of green teeth across the forewing, a green band and white dots on the hindwing
  birdwing: { ink: LIGHT,
    fore: [wash("#1E1A1C"), teeth("#3FA36B", 7, 150, 95, FORE_MID, APEX, OUTER)],
    hind: [wash("#1E1A1C") + line("#3FA36B", 100, [-80, 70, -280, 140, -420, 260]), spots(PAPER, 10, 26, 9, HIND_MID, RIM, FOOT)] },
  // deep maroon, a cream hem, a row of blue spots in the black inside it
  "mourning-cloak": { ink: LIGHT,
    fore: [wash("#4A2630"), edge("#2A1418", 95, APEX, OUTER) + edge("#EBD7A0", 48, APEX, OUTER) + spots("#6E8BD8", 15, 72, 7, FORE_MID, APEX, OUTER) + edge("#EBD7A0", 30, COSTA)],
    hind: [wash("#4A2630"), edge("#2A1418", 95, RIM, FOOT) + edge("#EBD7A0", 50, RIM, FOOT) + spots("#6E8BD8", 15, 73, 7, HIND_MID, RIM, FOOT)] },
  // brown, a cream band round a great eye at the forewing's tip, orange bars, two eyes and an orange hem below
  buckeye: { ink: LIGHT,
    fore: [wash("#7A5A44") + line("#EADCC0", 120, [-470, -860, -720, -560]),
      eye(-640, -655, ["#E8C25A", 60], [PLUM, 48], ["#5A5FA8", 29], [PLUM, 11]) + line("#E0782E", 34, [-200, -520, -280, -470]) + line("#E0782E", 34, [-270, -640, -350, -580]) + edge("#4A3428", 30, APEX, OUTER)],
    hind: [wash("#7A5A44") + edge("#E0782E", 70, RIM, FOOT),
      edge("#4A3428", 20, RIM, FOOT) + eye(-440, 250, ["#E8C25A", 66], [PLUM, 54], ["#8E4FA8", 32], [PLUM, 10]) + eye(-330, 420, ["#E8C25A", 50], [PLUM, 40], ["#8E4FA8", 22], [PLUM, 8])] },
  // the monarch's mimic: orange, black veins and hems with white dots, and a black line curving across the hindwing
  viceroy: { ink: DARK,
    fore: [wash("#E58838"), veins(PLUM, 13, FORE_BASE, 12, COSTA, APEX, OUTER, INNER) + edge(PLUM, 30, COSTA) + edge(PLUM, 80, APEX, OUTER) + edge(PLUM, 26, INNER) +
      dot(PLUM, -650, -930, 170) + spots(PAPER, 11, 42, 10, FORE_MID, OUTER) + dot(PAPER, -585, -860, 16) + dot(PAPER, -620, -805, 14)],
    hind: [wash("#E58838"), veins(PLUM, 13, HIND_BASE, 8, RIM, FOOT) + line(PLUM, 26, [-500, 170, -400, 310, -270, 390, -140, 380]) + edge(PLUM, 75, RIM, FOOT) +
      spots(PAPER, 10, 38, 11, HIND_MID, RIM, FOOT)] },
  // lemon yellow, an orange bar across the forewing, an orange hem on the hindwing
  sulphur: { ink: DARK,
    fore: [wash("#F3E27A") + line("#E8862E", 95, [-230, -400, -440, -660]), edge("#C9A441", 10, APEX, OUTER) + dot("#A46A2A", -480, -470, 16)],
    hind: [wash("#F3E27A") + edge("#EE9A3C", 95, RIM, FOOT), edge("#C9A441", 10, RIM, FOOT)] },
  // saffron, wide black borders, a black spot on the forewing and an orange one on the hindwing
  "clouded-yellow": { ink: DARK,
    fore: [wash("#F0A63C"), edge(PLUM, 80, APEX, OUTER) + edge(PLUM, 20, COSTA) + dot(PLUM, -400, -560, 30) + edge("#6B4A2C", 10, INNER)],
    hind: [wash("#F0A63C"), edge(PLUM, 70, RIM, FOOT) + dot("#E2622A", -320, 230, 30)] },
  // light brown, two eyes ringed in yellow on each wing, a dark line inside the hem
  satyr: { ink: LIGHT,
    fore: [wash("#8A6E55"), eye(-600, -660, [RING, 50], [PLUM, 38], ["#B9C4D8", 12]) + eye(-560, -470, [RING, 44], [PLUM, 33], ["#B9C4D8", 11]) +
      trace("#5E4636", 14, 95, FORE_MID, APEX, OUTER) + edge("#5E4636", 18, APEX, OUTER)],
    hind: [wash("#8A6E55"), eye(-470, 220, [RING, 50], [PLUM, 38], ["#B9C4D8", 12]) + eye(-400, 430, [RING, 46], [PLUM, 34], ["#B9C4D8", 11]) +
      trace("#5E4636", 14, 90, HIND_MID, RIM, FOOT) + edge("#5E4636", 18, RIM, FOOT)] },
  // a dead leaf: brown, a midrib running from the tip and veins branching off it
  leafwing: { ink: DARK,
    fore: [wash("#A07C50"), line("#5E4630", 18, [-625, -962, -200, -60]) + line("#5E4630", 10, [-519, -736, -660, -790]) + line("#5E4630", 10, [-519, -736, -450, -850]) +
      line("#5E4630", 10, [-412, -511, -580, -560]) + line("#5E4630", 10, [-412, -511, -330, -640]) + line("#5E4630", 10, [-306, -286, -480, -330]) +
      line("#5E4630", 10, [-306, -286, -220, -420]) + edge("#6E5236", 16, APEX, OUTER)],
    hind: [wash("#A07C50"), line("#5E4630", 18, [-40, 0, -470, 520]) + line("#5E4630", 10, [-147, 130, -330, 120]) + line("#5E4630", 10, [-147, 130, -120, 260]) +
      line("#5E4630", 10, [-298, 312, -480, 260]) + line("#5E4630", 10, [-298, 312, -250, 440]) + edge("#6E5236", 16, RIM, FOOT)] },
  // dark brown with a purple sheen, a curve of white spots on the forewing, a white band and an orange-ringed eye below
  emperor: { ink: LIGHT,
    fore: [wash("#33282A") + dot("#6C52A8", -120, -230, 330), dot(PAPER, -360, -700, 30) + dot(PAPER, -430, -620, 26) + dot(PAPER, -480, -540, 24) +
      dot(PAPER, -520, -460, 22) + dot(PAPER, -560, -380, 20) + eye(-640, -330, ["#E58A2E", 30], [PLUM, 18]) + edge("#1E1719", 24, APEX, OUTER)],
    hind: [wash("#33282A") + dot("#6C52A8", -60, 60, 230), line(PAPER, 70, [-80, 70, -260, 160, -470, 210]) + eye(-200, 440, ["#E58A2E", 44], [PLUM, 26]) + edge("#1E1719", 22, RIM, FOOT)] },
  // white with black veins and a black hem above, yellow below with red spots in a black border
  jezebel: { ink: RED, hindInk: DARK,
    fore: ["", veins(PLUM, 9, FORE_BASE, 12, COSTA, APEX, OUTER, INNER) + edge(PLUM, 70, APEX, OUTER) + spots(PAPER, 14, 40, 9, FORE_MID, APEX, OUTER) + edge(PLUM, 20, COSTA)],
    hind: [wash("#F2D04A"), veins(PLUM, 9, HIND_BASE, 8, RIM, FOOT) + edge(PLUM, 95, RIM, FOOT) + spots(SCARLET, 26, 50, 7, HIND_MID, RIM, FOOT)] },
  // orange with brown borders, a black eye with two white pupils at the tip, a brown hindwing with an orange heart
  gatekeeper: { ink: DARK, hindInk: LIGHT,
    fore: [wash("#E48A3A"), edge("#7A4A2A", 75, APEX, OUTER) + edge("#7A4A2A", 40, COSTA) + edge("#7A4A2A", 30, INNER) + dot(PLUM, -600, -840, 42) +
      dot(PAPER, -590, -856, 9) + dot(PAPER, -612, -824, 9) + line("#6A3E22", 44, [-260, -420, -380, -560])],
    hind: [wash("#7A4A2A") + dot("#E48A3A", -320, 260, 150), dot(PAPER, -200, 455, 9) + edge("#5A3420", 20, RIM, FOOT)] },
  // grey-brown, a buff band inside the hem holding two small eyes
  grayling: { ink: LIGHT,
    fore: [wash("#6E6258") + edge("#D9B27A", 160, APEX, OUTER) + edge("#6E6258", 50, APEX, OUTER), eye(-600, -700, [PLUM, 34], [PAPER, 9]) + eye(-620, -440, [PLUM, 30], [PAPER, 8])],
    hind: [wash("#6E6258") + edge("#CDB08A", 150, RIM, FOOT) + edge("#6E6258", 45, RIM, FOOT), eye(-200, 440, [PLUM, 22], [PAPER, 6])] },
  // black, rows of cream spots, orange spots along the hem
  checkerspot: { ink: LIGHT,
    fore: [wash("#1F1A1C"), spots("#E0592E", 20, 38, 9, FORE_MID, APEX, OUTER) + spots("#F1E6CC", 15, 105, 8, FORE_MID, APEX, OUTER) + spots("#F1E6CC", 14, 170, 7, FORE_MID, APEX, OUTER) +
      dot("#E0592E", -260, -420, 22) + dot("#E0592E", -330, -560, 20)],
    hind: [wash("#1F1A1C"), spots("#E0592E", 22, 40, 8, HIND_MID, RIM, FOOT) + spots("#F1E6CC", 15, 105, 7, HIND_MID, RIM, FOOT) + spots("#F1E6CC", 13, 165, 6, HIND_MID, RIM, FOOT)] },
  // orange laced with fine black lines, black borders with pale crescents
  crescent: { ink: DARK,
    fore: [wash("#E7893C"), edge(PLUM, 90, APEX, OUTER) + edge(PLUM, 26, COSTA) + trace(PLUM, 12, 150, FORE_MID, APEX, OUTER) + trace(PLUM, 12, 215, FORE_MID, APEX, OUTER) +
      line(PLUM, 12, [-180, -400, -300, -300]) + line(PLUM, 12, [-240, -540, -360, -440]) + spots("#F3E3C4", 12, 45, 8, FORE_MID, APEX, OUTER)],
    hind: [wash("#E7893C"), edge(PLUM, 85, RIM, FOOT) + trace(PLUM, 12, 140, HIND_MID, RIM, FOOT) + spots("#F3E3C4", 14, 45, 7, HIND_MID, RIM, FOOT)] },
  // rust, chequered with small dark spots, two silver lines running inside the hem
  metalmark: { ink: LIGHT,
    fore: [wash("#C4622E"), trace("#E3E1DA", 9, 45, FORE_MID, APEX, OUTER) + trace("#E3E1DA", 9, 80, FORE_MID, APEX, OUTER) + edge("#5A2E1C", 22, APEX, OUTER) +
      dot("#5A2E1C", -280, -480, 17) + dot("#5A2E1C", -350, -600, 16) + dot("#5A2E1C", -420, -700, 15) + dot("#5A2E1C", -380, -420, 17) + dot("#5A2E1C", -470, -540, 16) +
      dot("#5A2E1C", -540, -650, 14) + dot("#5A2E1C", -460, -330, 16) + dot("#5A2E1C", -560, -440, 14)],
    hind: [wash("#C4622E"), trace("#E3E1DA", 9, 45, HIND_MID, RIM, FOOT) + trace("#E3E1DA", 9, 80, HIND_MID, RIM, FOOT) + edge("#5A2E1C", 22, RIM, FOOT) +
      dot("#5A2E1C", -250, 150, 16) + dot("#5A2E1C", -350, 230, 15) + dot("#5A2E1C", -280, 330, 14) + dot("#5A2E1C", -430, 300, 14)] },
  // black, a broad red patch on the forewing, a thin yellow bar across the hindwing
  longwing: { ink: LIGHT,
    fore: [wash("#1E1A1C") + line("#D9362B", 180, [-330, -650, -560, -470]), ""],
    hind: [wash("#1E1A1C") + line("#F0D040", 36, [-100, 20, -300, 90, -470, 170]), ""] },
  // black, long yellow stripes across both wings
  zebra: { ink: LIGHT,
    fore: [wash("#1E1A1C") + line("#F2DA5A", 46, [-150, -330, -560, -830]) + line("#F2DA5A", 40, [-240, -250, -660, -620]) + line("#F2DA5A", 34, [-380, -150, -700, -400]), ""],
    hind: [wash("#1E1A1C") + line("#F2DA5A", 40, [-60, 60, -470, 160]) + line("#F2DA5A", 30, [-120, 230, -520, 380]), spots("#F2DA5A", 9, 28, 8, HIND_MID, RIM, FOOT)] },
  // grey-brown, a pale band across the forewing, one great owl's eye on each hindwing
  owl: { ink: LIGHT,
    fore: [wash("#6B5A4E") + line("#E8D9B0", 90, [-230, -700, -650, -380]), edge("#4A3C34", 30, APEX, OUTER)],
    hind: [wash("#6B5A4E"), eye(-380, 280, ["#E8C25A", 125], [PLUM, 100], ["#3A2E2A", 70], [PLUM, 40]) + dot(PAPER, -360, 255, 14) + edge("#4A3C34", 30, RIM, FOOT)] },
  // light orange, rows of black spots, four black brands along the forewing's veins
  "silver-washed": { ink: DARK,
    fore: [wash("#E99A4A"), line(PLUM, 30, [-230, -300, -330, -380]) + line(PLUM, 30, [-280, -420, -390, -500]) + line(PLUM, 28, [-320, -540, -440, -610]) +
      line(PLUM, 24, [-360, -650, -470, -710]) + spots(PLUM, 15, 45, 9, FORE_MID, APEX, OUTER) + spots(PLUM, 18, 120, 7, FORE_MID, APEX, OUTER) + edge(PLUM, 12, APEX, OUTER)],
    hind: [wash("#E99A4A"), spots(PLUM, 14, 42, 8, HIND_MID, RIM, FOOT) + spots(PLUM, 16, 115, 6, HIND_MID, RIM, FOOT) + edge(PLUM, 12, RIM, FOOT)] },
  // dark brown, rows of orange patches, a white-chequered fringe
  duke: { ink: LIGHT,
    fore: [wash("#4A3328"), spots("#E39A48", 20, 70, 8, FORE_MID, APEX, OUTER) + spots("#E39A48", 22, 150, 7, FORE_MID, APEX, OUTER) + spots("#E39A48", 18, 230, 6, FORE_MID, APEX, OUTER) +
      spots(PAPER, 8, 14, 12, FORE_MID, APEX, OUTER)],
    hind: [wash("#4A3328"), spots("#E39A48", 20, 70, 7, HIND_MID, RIM, FOOT) + spots("#E39A48", 18, 145, 5, HIND_MID, RIM, FOOT) + spots(PAPER, 8, 14, 10, HIND_MID, RIM, FOOT)] },
};

/** The species an agent is named for: a house agent carries the bare name, a lent one adds a three-letter tag. */
export const speciesOf = (name: unknown) => {
  const n = String(name ?? "").toLowerCase(), bare = n.replace(/-[a-z0-9]{3}$/, "");
  return SPECIES[n] ? n : SPECIES[bare] ? bare : "";
};
