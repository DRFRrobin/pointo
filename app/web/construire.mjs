// Construit le moteur WebAssembly de la version navigateur dans app/web/pkg :
// cargo (cible wasm32-unknown-unknown, clang requis pour SQLite) puis wasm-bindgen.
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join, delimiter } from "node:path";
import { fileURLToPath } from "node:url";

const ici = dirname(fileURLToPath(import.meta.url));
const env = { ...process.env };
// clang de LLVM installé à l'emplacement habituel de Windows, s'il n'est pas déjà dans le PATH.
const llvm = "C:\\Program Files\\LLVM\\bin";
if (process.platform === "win32" && existsSync(llvm)) env.PATH = `${llvm}${delimiter}${env.PATH}`;
const lancer = (programme, args) => execFileSync(programme, args, { cwd: ici, env, stdio: "inherit" });

lancer("cargo", ["build", "--release", "--target", "wasm32-unknown-unknown"]);
lancer("wasm-bindgen", ["--target", "web", "--out-dir", "pkg", "--no-typescript", join("target", "wasm32-unknown-unknown", "release", "pointo_web.wasm")]);
console.log("Moteur prêt dans app/web/pkg.");
