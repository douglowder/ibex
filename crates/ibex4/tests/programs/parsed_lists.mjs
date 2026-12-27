// with: --adopt
// Lists and tables in parsed objects that become parts of instances.
class Item {
  constructor(from) {
    this.tags = [];
    this.sizes = { small: 1 };
    for (const name of Object.keys(from)) this[name] = from[name];
  }
  describe() {
    const { tags, rows, sizes } = this;
    const all = tags.map((t) => (t === "red" ? "RED" : t === "blue" ? "BLUE" : t)).join("+");
    return all + " " + (rows ? rows.map((r) => r.map((x) => x * 2).join(",")).join("|") : "-") + " " + Object.keys(sizes).length;
  }
}
const sizes = {};
for (let i = 0; i < 100; i++) sizes["size" + i] = i;
const items = [
  new Item({ tags: ["red", "blue"], rows: [[1, 2], [3, 4.5]] }),
  new Item({ tags: ["blue"], sizes, parts: [{ id: 1, at: { x: 1, y: 2 } }, { id: 2, at: { x: 3, y: 4 }, tags: ["red"] }] }),
  new Item({}),
];
items.forEach((x) => console.log(x.describe()));
const text = JSON.stringify(items);
const again = JSON.parse(text).map((x) => new Item(x));
again.forEach((x) => console.log(x.describe()));
console.log(JSON.stringify(again) === text);
console.log(again[1].parts.map((p) => p.id + ":" + p.at.x * p.at.y + (p.tags ? p.tags[0] === "red" : "")).join(" "));
console.log(again[1].sizes.size42 + again[1].sizes["size" + 57], again[0].rows[1][1], again[0].rows.length);
// Lists that grow, shrink and move.
again[0].tags.push("red");
again[0].rows.push([7]);
again[0].rows[0].length = 1;
again[1].parts[0].at.z = 9;
again[1].sizes.more = 1000;
delete again[1].sizes.size0;
console.log(again[0].describe(), JSON.stringify(again[1].parts), Object.keys(again[1].sizes).length, again[1].describe());
const [empty] = JSON.parse('[{"tags":[],"rows":[[]],"sizes":{},"parts":[]}]').map((x) => new Item(x));
console.log(empty.describe(), empty.rows[0].length, empty.parts.length, empty.tags[0]);
empty.parts.push({ id: 5, at: { x: 6, y: 7 } });
console.log(empty.parts[0].at.x, JSON.stringify(empty));
