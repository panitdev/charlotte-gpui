// Run from the charlotte-gpui root with Bun, Playwright and Chromium installed.
const { chromium } = require("playwright")
const { execFileSync } = require("node:child_process")
const fs = require("node:fs")
const assert = require("node:assert/strict")

const cwd = "../charlotte"
const assets = cwd + "/storybook-static/assets"
const css = fs.readFileSync(assets + "/" + fs.readdirSync(assets).find(s => /^preview-.*\.css$/.test(s)), "utf8")
const script = execFileSync("bun", ["-"], { cwd, encoding: "utf8", input: `
const result = await Bun.build({
  entrypoints: ["./packages/switch/src/index.tsx"], target: "browser", minify: true,
  define: { "process.env.NODE_ENV": '"production"' },
  plugins: [{
    name: "grid",
    setup(build) {
      build.onLoad({ filter: /switch\\/src\\/index.tsx$/ }, async ({path}) => ({
        loader: "tsx",
        contents: (await Bun.file(path).text()).replace("if (reduceMotion) return", "if (reduceMotion || window.skipLens) return") +
          'import { createRoot } from "react-dom/client"; createRoot(document.querySelector("main")).render(Array.from({ length: 100 }, (_, i) => <Switch key={i} />))'
      }))
    },
  }],
})
if (!result.success) throw new AggregateError(result.logs)
console.log(await result.outputs[0].text())
` })

async function run(browser, glass) {
  const page = await browser.newPage({ viewport: { width: 960, height: 720 }, deviceScaleFactor: 1 })
  page.on("pageerror", error => console.error(error))
  await page.setContent('<main style="display:grid;grid-template-columns:repeat(10,46px);gap:16px;padding:20px"></main>')
  await page.addStyleTag({ content: css })
  await page.evaluate(skip => { window.skipLens = skip }, !glass)
  await page.addScriptTag({ type: "module", content: script })
  const first = page.locator('[role=switch]').first()
  const { x, y, width, height } = await first.boundingBox({ timeout: 3000 })
  assert.equal(await page.locator('[role=switch]').count(), 100)
  assert.deepEqual([width, height], [46, 20])
  const client = await page.context().newCDPSession(page)
  await client.send("Performance.enable")
  const duration = async () => (await client.send("Performance.getMetrics")).metrics.find(m => m.name === "TaskDuration").value
  await page.mouse.move(x + 10, y + 10)
  await page.mouse.down()
  const drag = frames => first.evaluate((el, frames) => new Promise(resolve => {
    const times = []
    const box = el.getBoundingClientRect()
    function step(now) {
      const x = 17 - Math.abs((times.length % 14 - 7) * 2)
      el.dispatchEvent(new PointerEvent("pointermove", {
        bubbles: true, pointerType: "mouse", pointerId: 1, buttons: 1,
        clientX: box.x + 10 + x, clientY: box.y + 10,
      }))
      times.push(now)
      if (times.length === frames) resolve(times)
      else requestAnimationFrame(step)
    }
    requestAnimationFrame(step)
  }), frames)
  await drag(42)
  assert.equal(await page.locator('[data-slot=switch-thumb]').count(), Number(glass))
  if (glass) assert.match(await first.locator("[data-slot=switch-thumb] > span > span").evaluate(el => getComputedStyle(el).backdropFilter), /blur/)
  const start = await duration()
  const times = await drag(112)
  const task = ((await duration()) - start) * 1000
  const dt = times.slice(1).map((t, i) => t - times[i]).sort((a, b) => a - b)
  console.log({ glass, frames: times.length, taskMs: task, taskMsPerMove: task/times.length,
    p95RafMs: dt[Math.ceil(dt.length * .95)-1], intervalsOver25ms: dt.filter(v => v > 25).length })
  await page.mouse.up()
  await page.close()
}

;(async () => {
  const browser = await chromium.launch({ executablePath: "/usr/bin/chromium" })
  try {
    console.log(browser.version())
    for (const glass of [false, true, true, false]) await run(browser, glass)
  } finally {
    await browser.close()
  }
})()
