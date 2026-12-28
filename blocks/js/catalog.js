// What the blocks are: their family, what each place takes, and the examples that can be dragged.
// The examples are written in Colibri: the real parser turns them into blocks.

/** Families, in the order of the page. The first ones are shown at once, the others on demand. */
export const FAMILIES = [
  ["show", ["print(\"Hello!\")", "= ask(\"Your name?\")", "= \"Hello {name}\""],
    ["write(\"Hello \")", "= color(\"Bravo!\", \"green\")", "= number(\"12\")", "= text(12)", "= is_number(answer)", "print()", "clear()"]],
  ["variables", ["score = 0", "score += 1"], ["score -= 1", "score *= 2", "a, b = b, a", "global score"]],
  ["loops", ["repeat 10", "for i in 1 to 10", "repeat"], ["while score < 10", "for fruit in fruits", "= 1 to 10", "= 0 to 100 step 10", "break", "continue"]],
  ["choices", ["if true", "if true\nelse", "= score == 10", "= true"],
    ["match score\n    1, 2\n        pass\n    else\n        pass", "= score > 10", "= true and true", "= true or true", "= not true", "= \"kiwi\" in fruits", "= \"big\" if score > 10 else \"small\"", "try\ncatch error", "fail(\"It didn't work\")", "pass"]],
  ["maths", ["= 1 + 2", "= 5 - 2", "= 3 * 4", "= 10 / 2", "= random(1, 6)"],
    ["= 7 // 2", "= 7 % 2", "= 2 ** 3", "= round(3.14159, 2)", "= floor(2.7)", "= ceil(2.1)", "= abs(-5)", "= min(3, 8)", "= max(3, 8)", "= sqrt(9)", "= sin(1)", "= cos(1)", "= pi"]],
  ["game", ["game.open(\"My game\", 800, 600)\nwhile game.running()\n    game.clear(\"black\")", "game.circle(400, 300, 40, \"red\")", "game.rect(300, 200, 120, 80, \"orange\")", "game.text(\"Bravo!\", 20, 20, \"white\")", "= game.key(\"right\")"],
    ["game.clear(\"black\")", "game.line(100, 100, 300, 200, \"white\", 4)", "game.image(\"cat.png\", 100, 100)", "= game.pressed(\"space\")", "= game.clicked()", "= game.mouse_down()", "= game.mouse_x()", "= game.mouse_y()", "= game.touch(0, 0, 50, 50, 25, 25, 50, 50)", "= game.width()", "= game.height()", "game.full_screen()"]],

  ["lists", ["fruits = [\"kiwi\", \"apple\", \"banana\"]", "fruits.add(\"cherry\")", "= fruits[0]", "= len(fruits)"],
    ["for i, fruit in fruits", "fruits[0] = \"cherry\"", "fruits.insert(0, \"cherry\")", "fruits.remove(\"kiwi\")", "fruits.remove_at(0)", "= fruits.pop()", "fruits.sort()", "fruits.shuffle()", "fruits.reverse()", "fruits.clear()", "= fruits.find(\"apple\")", "= fruits.join(\", \")", "= \"kiwi\" in fruits", "= fruits.copy()", "= pick(fruits)", "= sum([1, 2, 3])", "= [x * 2 for x in 1 to 5]",
      "ages = {\"Zoe\": 12, \"Max\": 9}", "ages[\"Zoe\"] = 13", "= ages[\"Zoe\"]", "= ages.get(\"Li\", 0)", "for name, age in ages", "ages.remove(\"Max\")", "= ages.keys()"]],
  ["texts", ["= \"Hello {name}\"", "= len(\"kiwi\")", "= \"kiwi\".upper()"],
    ["= \"kiwi\".lower()", "= \"kiwi\"[0]", "= \"one, two\".split(\", \")", "= \"one, two\".replace(\"one\", \"two\")", "= \"kiwi\".starts_with(\"k\")", "= \"kiwi\".ends_with(\"i\")", "= \"kiwi\".find(\"w\")", "= \"  kiwi \".trim()", "= \"i\" in \"kiwi\"", "= \"kiwi\" * 3"]],
  ["functions", ["func greet(name)\n    print(\"Hello {name}\")", "return 0"], ["func double(size)\n    return size * 2", "return", "global score", "= parallel [x * 2 for x in 1 to 5]"]],
  ["things", ["thing Hero\n    name = \"Zoe\"\n    life = 100\n    func hit(damage)\n        life -= damage"], ["= self"]],
  ["ui", ["ui.open(\"My window\", 360, 420)\nwhile ui.running()\n    ui.title(\"Hello!\")", "ui.label(\"Your name\")", "if ui.button(\"Click me\")\n    print(\"Bravo!\")", "name = ui.field(name)"],
    ["ui.title(\"Hello!\")", "size = ui.slider(size, 10, 40)", "loud = ui.check(\"Louder\", loud)", "= ui.button(\"Click me\")", "ui.columns(2)", "ui.line()", "ui.space(20)", "ui.look(\"dark\")"]],
  ["sounds", ["game.beep(440, 0.2)"], ["game.sound(\"jump.wav\")", "game.music(\"song.wav\")", "game.stop_music()"]],
  ["time", ["= random(1, 6)", "wait(1)", "= pick([\"kiwi\", \"apple\", \"banana\"])"], ["= random()", "= time()", "= date()", "quit()"]],
  ["files", ["# ", "import game", "write_file(\"notes.txt\", \"Hello!\")", "= read_file(\"notes.txt\")"], ["append_file(\"notes.txt\", \"Hello!\")", "= file_exists(\"notes.txt\")", "delete_file(\"notes.txt\")", "import chart", "import table", "import stats", "import web", "import json", "import store", "import net", "use \"tools\""]],
];
export const FIRST_FAMILIES = 6;

/** The first value of the names of the examples, when the program doesn't have them yet. */
export const STARTS = {
  score: "score = 0", name: "name = \"Zoe\"", answer: "answer = \"12\"", fruits: "fruits = [\"kiwi\", \"apple\", \"banana\"]", ages: "ages = {\"Zoe\": 12, \"Max\": 9}",
  size: "size = 20", loud: "loud = false", a: "a = 1", b: "b = 2",
};

// What each place takes: number, text, yes, color, key, list, file, sound, var, or any. After >: what
// it gives (nothing: the block is a line). `=` is the value of a place that can be added.
const SIGNS = `
print ...any | write ...any | ask t:text > text | color t:any paint:shade > text | clear | number t:text > number | text x:any > text
is_number t:text > yes | fail t:text | wait seconds:number | quit | time > number | date > text | len x:any > number
round x:number decimals:number=2 > number | floor x:number > number | ceil x:number > number | abs x:number > number
min ...number > number | max ...number > number | sum l:list > number | sqrt x:number > number | sin x:number > number | cos x:number > number | tan x:number > number
asin x:number > number | acos x:number > number | atan x:number > number | atan2 y:number x:number > number | exp x:number > number | log x:number > number | log10 x:number > number
random low:number high:number > number | pick_item l:list > any
read_file f:text > text | write_file f:text t:any | append_file f:text t:any | file_exists f:text > yes | delete_file f:text | list_files d:text > list | make_folder d:text | folder_exists d:text > yes | args > list
.upper > text | .lower > text | .trim > text | .replace old:text new:text > text | .split by:text > list | .lines > list | .starts_with t:text > yes | .ends_with t:text > yes
.add x:any | .insert place:number x:any | .remove x:any | .remove_at place:number | .pop > any | .clear | .sort | .sort_by name:text | .reverse | .shuffle
.find x:any > number | .join by:text > text | .copy > list | .get name:any start:any > any | .keys > list | .values > list
game.open title:text width:number height:number resize:yes=true | game.running > yes | game.close | game.full_screen on:yes=true | game.width > number | game.height > number
game.clear paint:color | game.circle x:number y:number radius:number paint:color="white" | game.rect x:number y:number width:number height:number paint:color="white" round:number=8
game.line x1:number y1:number x2:number y2:number paint:color="white" thick:number=2 | game.text t:text x:number y:number paint:color="white" size:number=24 | game.text_width t:text size:number=24 > number
game.image file:file x:number y:number scale:number=2 turn:number=45 flip:yes=true smooth:yes=false columns:number=2 rows:number=2 part:number=0 | game.image_width file:file > number | game.image_height file:file > number
game.key name:key > yes | game.pressed name:key repeats:yes=true > yes | game.typed > text | game.mouse_x > number | game.mouse_y > number | game.mouse_down button:side="right" > yes | game.clicked button:side="right" > yes | game.wheel > number
game.touch x1:number y1:number width1:number height1:number x2:number y2:number width2:number height2:number > yes | game.pixel x:number y:number > text
game.beep note:number seconds:number=0.2 volume:number=0.5 | game.sound file:sound volume:number=0.5 | game.music file:sound volume:number=0.5 | game.stop_music
ui.open title:text width:number height:number | ui.running every:number=0.02 > yes | ui.title t:text | ui.label t:text size:number=24 paint:color="red" align:align="center" | ui.button t:text main:yes=true > yes
ui.field value:any hint:text="..." secret:yes=true > text | ui.check t:text on:yes > yes | ui.slider value:number low:number high:number step:number=1 > number | ui.menu items:list chosen:any > any | ui.list items:list chosen:any lines:number=8 > any
game.picture pixels:list width:number height:number | game.make_picture name:text colors:list width:number height:number | game.triangles corners:list picture:file="cat.png" light:yes=true | game.has_card > yes
game.pad button:text player:number=2 > yes | game.pad_pressed button:text player:number=2 > yes | game.stick name:text player:number=2 > number | game.has_pad player:number=2 > yes
ui.close | ui.sides widths:any | ui.next_side | ui.columns widths:any | ui.line | ui.space size:number | ui.look name:look | ui.image file:file height:number=100`;

/** key -> { params: [{ name, type, start }], many, gives } */
export const CALLS = new Map(SIGNS.split(/[\n|]/).map(s => s.trim()).filter(Boolean).map(s => {
  const [left, gives = ""] = s.split(" > "), [key, ...params] = left.split(/ +/);
  const many = params[0]?.startsWith("...") ? params.shift().slice(3) : "";
  return [key, { gives, many, params: params.map(p => { const [, name, type, start] = p.match(/^(\w+):(\w+)(?:=(.*))?$/); return { name, type, start }; }) }];
}));

const KINDS = { if: ["yes"], elif: ["yes"], while: ["yes"], repeat: ["number"], not: ["yes"], minus: ["number"], pick: ["yes", "any", "any"], to: ["number", "number", "number"], each: ["any", "list", "yes"], for: ["list"], set: ["target", "any"], change: ["target", "any"], at: ["any", "any"] };
const YES = new Set(["==", "!=", "<", "<=", ">", ">=", "in", "not in", "and", "or"]);

/** The modules that a program can use, with the short names that it gives them. */
export const MODULES = ["game", "ui", "web", "json", "store", "net", "chart", "table", "stats", "csv"];

/** What a call is: "print", ".add" or "game.circle". */
export function keyOf(n) {
  if (n.kind === "call") return n.text === "pick" ? "pick_item" : n.text;
  if (n.kind === "method") return n.args[0].kind === "name" && MODULES.includes(n.args[0].text) ? n.args[0].text + "." + n.text : "." + n.text;
  if (n.kind === "op") return "op " + n.text;
  if (n.kind === "change") return "change " + n.text;
  return n.kind;
}
/** The number of the parameter that the value number `i` of a call is for. */
export function paramAt(n, i) {
  const call = CALLS.get(keyOf(n)), from = n.kind === "method" ? 1 : 0;
  if (n.names?.[i]) return call ? call.params.findIndex(p => p.name === n.names[i]) : -1;
  return i - from;
}
/** What the place number `i` of a block takes. */
export function takes(n, i) {
  if (n.kind === "call" || n.kind === "method") {
    if (n.kind === "method" && i === 0) return "any";
    const call = CALLS.get(keyOf(n));
    return call ? call.many || call.params[paramAt(n, i)]?.type || "any" : "any";
  }
  if (n.kind === "op") return n.text === "and" || n.text === "or" ? "yes" : ["-", "*", "/", "//", "%", "**"].includes(n.text) && i === 1 ? "number" : "any";
  if (n.kind === "change") return i === 0 ? "target" : "any";
  return KINDS[n.kind]?.[i] ?? "any";
}
/** What a value is, when it can be known: yes, number, text, list, map, or any. */
export function gives(n) {
  switch (n.kind) {
    case "number": case "minus": return "number";
    case "text": case "join": return "text";
    case "bool": case "not": case "chain": return "yes";
    case "list": case "each": case "parallel": case "to": return "list";
    case "map": return "map";
    case "op": return YES.has(n.text) ? "yes" : n.text === "+" || n.text === "*" ? "any" : "number";
    case "call": case "method": return CALLS.get(keyOf(n))?.gives || "any";
    default: return "any";
  }
}
/** Is it a line, like "show", and not a value? Only for what a program doesn't define itself. */
export const isLine = n => (n.kind === "call" || n.kind === "method") && CALLS.has(keyOf(n)) && !CALLS.get(keyOf(n)).gives;

/** The family of a block: its color. */
const HOME = {
  show: "print write ask color clear number text is_number join", variables: "set change swap name global", loops: "repeat for while break continue to", choices: "if elif else match case pass op_yes not bool pick try catch fail chain",
  maths: "minus op round floor ceil abs min max sum sqrt sin cos tan asin acos atan atan2 exp log log10 parallel", lists: "list map at each .add .insert .remove .remove_at .pop .clear .sort .sort_by .reverse .shuffle .find .join .copy .get .keys .values",
  texts: "len .upper .lower .trim .replace .split .lines .starts_with .ends_with", functions: "func return invoke", things: "thing has dot self", time: "random pick_item wait time date quit",
  sounds: "game.beep game.sound game.music game.stop_music", files: "import use read_file write_file append_file file_exists delete_file list_files make_folder folder_exists args note code",
};
const FAMILY = new Map(Object.entries(HOME).flatMap(([f, keys]) => keys.split(" ").map(k => [k, f])));
export function familyOf(n) {
  if (n.kind === "op") return YES.has(n.text) ? "choices" : "maths";
  if (n.kind === "change") return "variables";
  if (n.kind === "name" && n.text === "pi") return "maths";
  const key = keyOf(n), known = FAMILY.get(key);
  if (known) return known;
  if (key.startsWith("game.")) return "game";
  if (key.startsWith("ui.")) return "ui";
  if (n.kind === "method") return MODULES.includes(key.split(".")[0]) ? "files" : "things";
  return n.kind === "call" && /^\p{Lu}/u.test(n.text) ? "things" : "functions";
}

/** Signs that can take the place of one another. */
export const SIGN_GROUPS = [["+", "-", "*", "/", "//", "%", "**"], ["==", "!=", "<", "<=", ">", ">="], ["and", "or"], ["in", "not in"], ["+=", "-=", "*=", "/="]];

export const COLORS = ["white", "black", "gray", "red", "orange", "yellow", "green", "blue", "pink", "purple", "brown", "cyan"];
export const SHADES = ["red", "green", "yellow", "blue", "pink", "cyan", "white", "gray", "bold"]; // color(...), in a terminal
export const KEYS = ["left", "right", "up", "down", "space", "enter", ..."abcdefghijklmnopqrstuvwxyz0123456789", "escape", "tab", "shift", "backspace"];
export const WORDS = "if else elif while repeat for in func thing return break continue and or not true false global self try catch match pass".split(" ");
