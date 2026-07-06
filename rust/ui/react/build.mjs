// Build the UI as vendor.js + app.js. The runtime is split into two bundles so
// hot reload can re-run app.js without recreating the React reconciler — see the
// bevy-react docs for the why.
//
// The vendor bundle is built here instead of via `buildVendor` from
// bevy-react/build-lib: bevy-react is a `file:` link into its development
// workspace, whose own node_modules also contain react. Without the aliases
// below the vendor bundle would hold TWO React copies (ours + the workspace's),
// breaking hooks at runtime ("Invalid hook call").
//
// Usage: `node build.mjs` (one-shot), `--watch`, or `--prod`.

import * as esbuild from "esbuild";
import { createRequire } from "node:module";
import { dirname } from "node:path";
import { buildApp, watchApp, VENDOR_KEYS } from "bevy-react/build-lib";

const watch = process.argv.includes("--watch");
const prod = process.argv.includes("--prod");
const cwd = process.cwd();

const require = createRequire(import.meta.url);
const pkgDir = (name) => dirname(require.resolve(`${name}/package.json`));
const alias = Object.fromEntries(
  ["react", "react-reconciler", "scheduler", "react-refresh"].map((name) => [
    name,
    pkgDir(name),
  ]),
);

// Same as build-lib's stub: the Fast Refresh runtime throws on load in
// production, and its only call site is dev-gated, so prod replaces it with
// an empty module.
const reactRefreshStubPlugin = {
  name: "react-refresh-stub",
  setup(build) {
    build.onResolve({ filter: /^react-refresh\/runtime$/ }, (args) => ({
      path: args.path,
      namespace: "react-refresh-stub",
    }));
    build.onLoad({ filter: /.*/, namespace: "react-refresh-stub" }, () => ({
      contents: "module.exports = {};",
      loader: "js",
    }));
  },
};

const vendorEntry = `
${VENDOR_KEYS.map((k, i) => `import * as _m${i} from ${JSON.stringify(k)};`).join("\n")}
globalThis.__bevyVendor = {
${VENDOR_KEYS.map((k, i) => `  ${JSON.stringify(k)}: _m${i},`).join("\n")}
};
`;

await esbuild.build({
  bundle: true,
  format: "iife",
  platform: "neutral",
  target: "es2022",
  define: {
    "process.env.NODE_ENV": JSON.stringify(prod ? "production" : "development"),
  },
  sourcemap: "inline",
  logLevel: "info",
  stdin: { contents: vendorEntry, resolveDir: cwd, loader: "ts" },
  outfile: "dist/vendor.js",
  jsx: "automatic",
  alias,
  plugins: prod ? [reactRefreshStubPlugin] : [],
});

const app = { entry: "src/index.tsx", outfile: "dist/app.js", prod, cwd };

if (watch) {
  await watchApp(app);
  console.log("[build] watching app sources (vendor built once)…");
} else {
  await buildApp(app);
  console.log("[build] vendor.js + app.js built");
}
