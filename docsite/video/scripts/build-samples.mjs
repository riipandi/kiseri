// Runs the samples crate and writes src/generated/samples.json: the snippets as written in its source,
// and the SQL and errors it really produced.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const root = new URL("..", import.meta.url);
const output = execFileSync("cargo", ["run", "--quiet", "--manifest-path", "samples/Cargo.toml"], {
  cwd: root,
  encoding: "utf8",
  env: { ...process.env, CARGO_TARGET_DIR: "../../target/video" },
});

const source = readFileSync(new URL("samples/src/main.rs", root), "utf8");
const snippets = {};
for (const [, name, body] of source.matchAll(/^ *\/\/ show: (\w+)\n([\s\S]*?)^ *\/\/ end$/gm)) {
  const lines = body.trimEnd().split("\n");
  const indent = Math.min(...lines.filter((l) => l.trim()).map((l) => l.search(/\S/)));
  snippets[name] = lines.map((l) => l.slice(indent)).join("\n");
}

const samples = { snippets, ...JSON.parse(output) };
writeFileSync(new URL("src/generated/samples.json", root), JSON.stringify(samples, null, 2) + "\n");
