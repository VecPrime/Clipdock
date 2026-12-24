// Writes latest.json, the file installed copies of Clipdock read to find updates.
// Usage: node scripts/latest-json.mjs v1.1.0
import { readdirSync, readFileSync, writeFileSync } from "node:fs";

const REPO = "https://github.com/VecPrime/Clipdock";
const dir = "src-tauri/target/release/bundle/nsis";
const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const tag = process.argv[2];

const installer = readdirSync(dir).find((f) => f.includes(`_${version}_`) && f.endsWith("-setup.exe"));
if (!installer) throw new Error(`No ${version} installer in ${dir}`);

writeFileSync(
  `${dir}/latest.json`,
  JSON.stringify(
    {
      version,
      pub_date: new Date().toISOString(),
      platforms: {
        "windows-x86_64": {
          signature: readFileSync(`${dir}/${installer}.sig`, "utf8").trim(),
          url: `${REPO}/releases/download/${tag}/${installer}`,
        },
      },
    },
    null,
    2,
  ),
);
